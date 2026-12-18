// SPDX-License-Identifier: GPL-3.0-or-later

use std::{env, fs, io::Write, os::unix::fs::MetadataExt, path::Path, process::Command};
use toml_edit::{DocumentMut, Item, Table, value};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const CONFIG: &str = "/etc/greetd/cosmic-greeter.toml";
const SESSION: &str = "/usr/bin/start-cosmic";

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    if !rustix::process::geteuid().is_root() {
        return Err("Administrator authorization is required".into());
    }
    let args: Vec<_> = env::args().skip(1).collect();
    let enable = match args.as_slice() {
        [action] if action == "enable" => true,
        [action] if action == "disable" => false,
        _ => return Err("Expected enable or disable".into()),
    };
    let uid: u32 = env::var("PKEXEC_UID")?.parse()?;
    if !(1000..65534).contains(&uid) {
        return Err("Expected a regular user account".into());
    }
    let entry = Command::new("/usr/bin/getent")
        .env_clear()
        .args(["passwd", &uid.to_string()])
        .output()?;
    let record = String::from_utf8(entry.stdout)?;
    let fields: Vec<_> = record.trim_end().split(':').collect();
    if !entry.status.success()
        || fields.len() != 7
        || fields[2].parse::<u32>()? != uid
        || fields[0].is_empty()
        || !fields[0]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
        || !fields[5].starts_with('/')
        || fields[6].ends_with("/nologin")
        || fields[6].ends_with("/false")
    {
        return Err("Unable to validate the calling account".into());
    }

    let manager = fs::canonicalize("/etc/systemd/system/display-manager.service")?;
    let unit = Command::new("/usr/bin/systemctl")
        .env_clear()
        .args([
            "show",
            "--property=ExecStart",
            "--value",
            "cosmic-greeter.service",
        ])
        .output()?;
    let arguments = String::from_utf8(unit.stdout)?;
    if manager.file_name().and_then(|name| name.to_str()) != Some("cosmic-greeter.service")
        || !unit.status.success()
        || !arguments.contains(&format!(" --config {CONFIG} ;"))
    {
        return Err("COSMIC Greeter is not using the supported configuration file".into());
    }
    let path = Path::new(CONFIG);
    let dir = path.parent().ok_or("Invalid configuration file path")?;
    secure(dir, true)?;
    secure(Path::new(SESSION), false)?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("cosmic-essentials-autologin.lock"))?;
    lock.try_lock()?;
    let metadata = secure(path, false)?;
    if metadata.len() > 64 * 1024 {
        return Err("Greeter configuration exceeds the size limit".into());
    }
    let original = fs::read_to_string(path)?;
    let Some(updated) = edit(&original, fields[0], enable)? else {
        return Ok(());
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let mut backup = tempfile::NamedTempFile::new_in(dir)?;
    backup.write_all(original.as_bytes())?;
    backup.as_file().sync_all()?;
    backup.persist_noclobber(dir.join(format!("cosmic-greeter.toml.essentials-{stamp}.bak")))?;

    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.as_file().set_permissions(metadata.permissions())?;
    temp.write_all(updated.as_bytes())?;
    temp.as_file().sync_all()?;
    if fs::read_to_string(path)? != original {
        return Err("Greeter configuration changed during this operation".into());
    }
    temp.persist(path)?;
    fs::File::open(dir)?.sync_all()?;
    Ok(())
}

fn secure(path: &Path, directory: bool) -> Result<fs::Metadata> {
    let metadata = fs::symlink_metadata(path)?;
    let valid_type = if directory {
        metadata.is_dir()
    } else {
        metadata.is_file()
    };
    if !valid_type
        || metadata.uid() != 0
        || metadata.gid() != 0
        || metadata.mode() & 0o022 != 0
        || (!directory && (metadata.mode() & 0o7000 != 0 || metadata.nlink() != 1))
    {
        return Err("Unsafe ownership or permissions on a system path".into());
    }
    Ok(metadata)
}

fn edit(original: &str, user: &str, enable: bool) -> Result<Option<String>> {
    let mut doc: DocumentMut = original.parse()?;
    let Some(default) = doc.get("default_session").and_then(Item::as_table) else {
        return Err("Greeter default session is missing".into());
    };
    if default.get("user").and_then(Item::as_str) != Some("cosmic-greeter")
        || !matches!(
            default.get("command").and_then(Item::as_str),
            Some("cosmic-greeter-start" | "/usr/bin/cosmic-greeter-start")
        )
    {
        return Err("Unrecognized COSMIC Greeter default session".into());
    }
    if let Some(initial) = doc.get("initial_session") {
        let recognized = initial.as_table().is_some_and(|table| {
            table.len() == 2
                && table.get("user").and_then(Item::as_str) == Some(user)
                && matches!(
                    table.get("command").and_then(Item::as_str),
                    Some(SESSION | "start-cosmic")
                )
        });
        if !recognized {
            return Err(
                "Existing automatic login belongs to a different account or session".into(),
            );
        }
        if enable {
            return Ok(None);
        }
        doc.remove("initial_session");
    } else if enable {
        let mut initial = Table::new();
        initial["user"] = value(user);
        initial["command"] = value(SESSION);
        doc["initial_session"] = Item::Table(initial);
    } else {
        return Ok(None);
    }
    Ok(Some(doc.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: &str = "# preserve\n[general]\nservice = \"cosmic-greeter\"\n[default_session]\nuser = \"cosmic-greeter\"\ncommand = \"cosmic-greeter-start\"\n";

    #[test]
    fn preserves_other_sections_and_refuses_other_accounts() {
        let enabled = edit(BASE, "test-user", true).unwrap().unwrap();
        assert!(enabled.starts_with(BASE));
        assert!(edit(&enabled, "other-user", false).is_err());
        assert!(edit(&enabled, "test-user", true).unwrap().is_none());
        assert_eq!(
            edit(&enabled, "test-user", false)
                .unwrap()
                .unwrap()
                .trim_end(),
            BASE.trim_end()
        );
    }

    #[test]
    fn refuses_custom_session_commands() {
        let custom =
            format!("{BASE}\n[initial_session]\nuser = \"test-user\"\ncommand = \"custom\"\n");
        assert!(edit(&custom, "test-user", false).is_err());
    }
}

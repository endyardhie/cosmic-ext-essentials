// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{APP_ID, Result};
use freedesktop_desktop_entry::{DesktopEntry, Iter, default_paths, get_languages_from_env};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    env, fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};
use url::Url;

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub path: PathBuf,
    pub applet: bool,
}

pub fn entries() -> Vec<Entry> {
    let locales = get_languages_from_env();
    let mut seen = HashSet::new();
    let flatpak = [
        env::var_os("HOME").map(|home| {
            PathBuf::from(home).join(".local/share/flatpak/exports/share/applications")
        }),
        Some(PathBuf::from("/var/lib/flatpak/exports/share/applications")),
    ]
    .into_iter()
    .flatten();
    let mut entries: Vec<_> = Iter::new(default_paths().chain(flatpak))
        .filter_map(|path| {
            let desktop = DesktopEntry::from_path(&path, Some(&locales)).ok()?;
            let id = desktop.id().to_owned();
            if !seen.insert(id.clone())
                || desktop.desktop_entry("Hidden") == Some("true")
                || desktop.desktop_entry("Type") != Some("Application")
            {
                return None;
            }
            let applet = desktop.desktop_entry("X-CosmicApplet") == Some("true");
            if !applet
                && (desktop.desktop_entry("NoDisplay") == Some("true")
                    || desktop
                        .desktop_entry("NotShowIn")
                        .is_some_and(|list| list.split(';').any(|name| name == "COSMIC")))
            {
                return None;
            }
            Some(Entry {
                id,
                name: desktop.name(&locales)?.into_owned(),
                path,
                applet,
                icon: desktop.icon().unwrap_or("application-x-executable").into(),
            })
        })
        .collect();
    entries.sort_unstable_by_key(|entry| entry.name.to_lowercase());
    entries
}

pub fn desktop_dir() -> Result<PathBuf> {
    let out = Command::new("xdg-user-dir").arg("DESKTOP").output()?;
    if !out.status.success() {
        return Err("XDG desktop directory is unavailable".into());
    }
    let path = PathBuf::from(String::from_utf8(out.stdout)?.trim_end_matches('\n'));
    if !path.is_absolute() || env::var_os("HOME").is_some_and(|home| path == home) {
        return Err("The XDG Desktop directory is disabled or is set to Home".into());
    }
    Ok(path)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Application,
    File,
    Url,
}

impl Kind {
    pub fn token(self) -> &'static str {
        match self {
            Self::Application => "app",
            Self::File => "file",
            Self::Url => "url",
        }
    }

    pub fn from_token(token: &str) -> Option<Self> {
        match token {
            "app" => Some(Self::Application),
            "file" => Some(Self::File),
            "url" => Some(Self::Url),
            _ => None,
        }
    }

    fn target(self, input: &str) -> Result<String> {
        if input.chars().any(char::is_control) || input.len() > 4096 {
            return Err("Invalid shortcut target".into());
        }
        match self {
            Self::Application => {
                if entries()
                    .iter()
                    .any(|entry| !entry.applet && entry.id == input)
                {
                    Ok(input.into())
                } else {
                    Err("Installed application was not found".into())
                }
            }
            Self::File => {
                let path = Path::new(input);
                if !path.is_absolute() || !path.exists() {
                    return Err("Choose an existing absolute file or folder path".into());
                }
                Ok(Url::from_file_path(path)
                    .map_err(|()| "Invalid file path")?
                    .into())
            }
            Self::Url => {
                let url = Url::parse(input)?;
                if !matches!(url.scheme(), "https" | "http")
                    || !url.username().is_empty()
                    || url.password().is_some()
                {
                    return Err("Choose an HTTP or HTTPS URL without embedded credentials".into());
                }
                Ok(url.into())
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Shortcut {
    pub kind: Kind,
    pub name: String,
    pub icon: String,
    pub input: String,
}

impl Shortcut {
    pub fn from_application(entry: &Entry) -> Self {
        Self {
            kind: Kind::Application,
            name: entry.name.clone(),
            icon: entry.icon.clone(),
            input: entry.id.clone(),
        }
    }

    pub fn save(&self, directory: &Path, replacing: Option<&Path>) -> Result<PathBuf> {
        if !directory.is_absolute()
            || self.name.trim().is_empty()
            || self.name.len() > 160
            || self.icon.len() > 512
            || self
                .name
                .chars()
                .chain(self.icon.chars())
                .any(char::is_control)
        {
            return Err("Invalid shortcut name, icon or Desktop directory".into());
        }
        let target = self.kind.target(&self.input)?;
        fs::create_dir_all(directory)?;
        let mut temp = tempfile::NamedTempFile::new_in(directory)?;
        let escape = |value: &str| value.replace('\\', "\\\\").replace(' ', "\\s");
        let encoded = encode(&target);
        let kind = self.kind.token();
        write!(
            temp,
            "[Desktop Entry]\nType=Application\nName={}\nIcon={}\nExec=cosmic-ext-essentials --open-shortcut {kind} {encoded}\nTerminal=false\nX-CosmicEssentials-Kind={kind}\nX-CosmicEssentials-Target={encoded}\n",
            escape(self.name.trim()),
            escape(&self.icon)
        )?;
        temp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o700))?;
        temp.as_file().sync_all()?;
        if let Some(path) = replacing {
            if path.parent() != Some(directory) || load_shortcut(path).is_none() {
                return Err("Only shortcuts created by Essentials can be edited here".into());
            }
            temp.persist(path)?;
            return Ok(path.to_owned());
        }
        let slug: String = self
            .name
            .chars()
            .take(64)
            .map(|ch| {
                if ch.is_ascii_alphanumeric() {
                    ch.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let slug = slug.trim_matches('-');
        let slug = if slug.is_empty() { "shortcut" } else { slug };
        let mut path = directory.join(format!("{APP_ID}.{slug}.desktop"));
        for index in 2..=100 {
            match temp.persist_noclobber(&path) {
                Ok(_) => return Ok(path),
                Err(err) if err.error.kind() == std::io::ErrorKind::AlreadyExists => {
                    temp = err.file
                }
                Err(err) => return Err(err.into()),
            }
            path = directory.join(format!("{APP_ID}.{slug}-{index}.desktop"));
        }
        Err("Too many shortcuts with this name".into())
    }
}

pub fn managed_shortcuts(directory: &Path) -> Vec<(PathBuf, Shortcut)> {
    let mut shortcuts: Vec<_> = fs::read_dir(directory)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let shortcut = load_shortcut(&path)?;
            Some((path, shortcut))
        })
        .collect();
    shortcuts.sort_unstable_by_key(|(_, shortcut)| shortcut.name.to_lowercase());
    shortcuts
}

fn load_shortcut(path: &Path) -> Option<Shortcut> {
    if !path
        .file_name()?
        .to_str()?
        .starts_with(&format!("{APP_ID}."))
        || path.extension()? != "desktop"
        || !fs::symlink_metadata(path).ok()?.is_file()
    {
        return None;
    }
    let desktop = DesktopEntry::from_path(path, None::<&[&str]>).ok()?;
    let kind = Kind::from_token(desktop.desktop_entry("X-CosmicEssentials-Kind")?)?;
    let target = decode(desktop.desktop_entry("X-CosmicEssentials-Target")?).ok()?;
    let input = if kind == Kind::File {
        Url::parse(&target)
            .ok()?
            .to_file_path()
            .ok()?
            .into_os_string()
            .into_string()
            .ok()?
    } else {
        target
    };
    Some(Shortcut {
        kind,
        input,
        name: desktop.name::<&str>(&[])?.into_owned(),
        icon: desktop.icon()?.into(),
    })
}

pub fn open_shortcut(kind: &str, encoded: &str) -> Result<()> {
    let target = decode(encoded)?;
    match Kind::from_token(kind).ok_or("Unknown shortcut kind")? {
        Kind::Application => {
            let entry = entries()
                .into_iter()
                .find(|entry| !entry.applet && entry.id == target)
                .ok_or("The application is unavailable")?;
            Command::new("gio").arg("launch").arg(entry.path).spawn()?;
        }
        kind => {
            let url = Url::parse(&target)?;
            let target = if kind == Kind::File {
                let path = url.to_file_path().map_err(|()| "Invalid file shortcut")?;
                let value = path.to_str().ok_or("Invalid UTF-8 path")?;
                kind.target(value)?
            } else {
                kind.target(&target)?
            };
            Command::new("gio").args(["open", &target]).spawn()?;
        }
    }
    Ok(())
}

pub fn panel_applets() -> BTreeMap<String, BTreeSet<String>> {
    use crate::backup::{PANEL, effective};
    effective::<Vec<String>>(PANEL, "entries")
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| {
            entry
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
        .map(|entry| {
            let namespace = format!("{PANEL}.{entry}");
            let center = effective::<Option<Vec<String>>>(&namespace, "plugins_center")
                .flatten()
                .unwrap_or_default();
            let (left, right) =
                effective::<Option<(Vec<String>, Vec<String>)>>(&namespace, "plugins_wings")
                    .flatten()
                    .unwrap_or_default();
            (entry, center.into_iter().chain(left).chain(right).collect())
        })
        .collect()
}

fn encode(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn decode(value: &str) -> Result<String> {
    if value.len() > 24576 || !value.len().is_multiple_of(2) || !value.is_ascii() {
        return Err("Invalid shortcut encoding".into());
    }
    let bytes = (0..value.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&value[i..i + 2], 16))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(String::from_utf8(bytes)?)
}

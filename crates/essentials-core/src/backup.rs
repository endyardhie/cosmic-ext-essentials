// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{APP_ID, Result, network::Unit};
use cosmic_config::{Config, ConfigGet};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub const PANEL: &str = "com.system76.CosmicPanel";
pub const BATTERY: &str = "com.system76.CosmicAppletBattery";
const PANEL_DEFAULT: &str = "com.system76.CosmicPanel.Panel";
const DOCK: &str = "com.system76.CosmicPanel.Dock";
const MAX_BYTES: usize = 128 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkSettings {
    pub interface: String,
    pub unit: Unit,
    pub seconds: u64,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            interface: String::new(),
            unit: Unit::Bytes,
            seconds: 1,
        }
    }
}

impl NetworkSettings {
    pub fn load() -> Self {
        Config::new(APP_ID, 1)
            .ok()
            .and_then(|config| config.get("network").ok())
            .filter(Self::valid)
            .unwrap_or_default()
    }

    fn valid(&self) -> bool {
        (1..=60).contains(&self.seconds)
            && self.interface.len() < 16
            && self
                .interface
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte))
    }
}

pub fn effective<T: serde::de::DeserializeOwned>(namespace: &str, key: &str) -> Option<T> {
    Config::new(namespace, 1).ok()?.get(key).ok()
}

#[derive(Clone, Copy, Debug)]
pub enum Preset {
    Classic,
    Minimal,
    Modern,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    version: u32,
    values: BTreeMap<String, Option<String>>,
}

#[derive(Clone, Debug)]
pub struct Change {
    pub key: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Store {
    config: PathBuf,
    history: PathBuf,
}

impl Store {
    pub fn for_user() -> Result<Self> {
        let config = cosmic_config::get_config_dir().ok_or("No user configuration directory")?;
        let history = cosmic_config::get_state_dir()
            .ok_or("No user state directory")?
            .join(APP_ID)
            .join("backups");
        Ok(Self::new(config, history))
    }

    pub fn new(config: PathBuf, history: PathBuf) -> Self {
        Self { config, history }
    }

    pub fn snapshot(&self) -> Result<Snapshot> {
        let values = keys()
            .map(|(namespace, key)| {
                let name = format!("{namespace}/{key}");
                Ok((name.clone(), self.read(&name)?))
            })
            .collect::<Result<_>>()?;
        Ok(Snapshot { version: 1, values })
    }

    pub fn defaults(&self) -> Result<Vec<Change>> {
        self.snapshot()?
            .values
            .keys()
            .map(|key| self.change(key, None))
            .filter(|change| {
                change
                    .as_ref()
                    .map(|change| change.before.is_some())
                    .unwrap_or(true)
            })
            .collect()
    }

    pub fn export(&self, destination: &Path) -> Result<()> {
        write_new(destination, &serde_json::to_vec_pretty(&self.snapshot()?)?)
    }

    pub fn preview_import(&self, path: &Path) -> Result<Vec<Change>> {
        let snapshot: Snapshot = serde_json::from_str(&read_bounded(path)?)?;
        if snapshot.version != 1 || snapshot.values.len() > keys().count() {
            return Err("Unsupported backup format".into());
        }
        snapshot
            .values
            .into_iter()
            .map(|(key, value)| self.change(&key, value))
            .filter(|item| {
                item.as_ref()
                    .map(|change| change.before != change.after)
                    .unwrap_or(true)
            })
            .collect()
    }

    pub fn history(&self) -> Result<Vec<PathBuf>> {
        let iter = match fs::read_dir(&self.history) {
            Ok(iter) => iter,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(err.into()),
        };
        let mut files: Vec<_> = iter
            .filter_map(|entry| {
                let entry = entry.ok()?;
                (entry.file_type().ok()?.is_file() && entry.path().extension()? == "json")
                    .then(|| entry.path())
            })
            .collect();
        files.sort_unstable_by(|a, b| b.cmp(a));
        Ok(files)
    }

    pub fn change(&self, key: &str, value: Option<String>) -> Result<Change> {
        validate(key, value.as_deref())?;
        Ok(Change {
            key: key.into(),
            before: self.read(key)?,
            after: value,
        })
    }

    pub fn preview_preset(&self, preset: Preset) -> Result<Vec<Change>> {
        let entries_key = format!("{PANEL}/entries");
        let anchor_key = format!("{PANEL_DEFAULT}/anchor");
        let size_key = format!("{PANEL_DEFAULT}/size");
        let entries = self.change(&entries_key, None)?;
        let current = match &entries.before {
            Some(raw) => ron::from_str::<Vec<String>>(raw)?,
            None => {
                effective(PANEL, "entries").ok_or("COSMIC panel configuration is unavailable")?
            }
        };
        if !current.iter().any(|name| name == "Panel") {
            return Err("No standard Panel entry was found".into());
        }
        let mut next = current;
        match preset {
            Preset::Classic | Preset::Minimal => next.retain(|name| name != "Dock"),
            Preset::Modern if !next.iter().any(|name| name == "Dock") => next.push("Dock".into()),
            Preset::Modern => {}
        }
        let (anchor, size) = match preset {
            Preset::Classic => ("Bottom", "M"),
            Preset::Minimal => ("Top", "XS"),
            Preset::Modern => ("Top", "S"),
        };
        let changes = [
            Change {
                after: Some(ron::to_string(&next)?),
                ..entries
            },
            self.change(&anchor_key, Some(anchor.into()))?,
            self.change(&size_key, Some(size.into()))?,
        ];
        Ok(changes
            .into_iter()
            .filter(|item| item.before != item.after)
            .collect())
    }

    pub fn preview_applet(&self, id: &str, enable: bool) -> Result<Vec<Change>> {
        let suffix = id
            .strip_prefix(APP_ID)
            .ok_or("Applet is outside the Essentials package")?;
        if !matches!(suffix, ".ShowDesktop" | ".NetworkSpeed" | ".SystemMonitor") {
            return Err("Applet is outside the Essentials package".into());
        }
        let entries =
            effective::<Vec<String>>(PANEL, "entries").ok_or("COSMIC panel is unavailable")?;
        let mut changes = Vec::new();
        for (name, namespace) in [("Panel", PANEL_DEFAULT), ("Dock", DOCK)] {
            if !entries.iter().any(|entry| entry == name) || (enable && name != "Panel") {
                continue;
            }
            let center_key = format!("{namespace}/plugins_center");
            let wings_key = format!("{namespace}/plugins_wings");
            let center = effective::<Option<Vec<String>>>(namespace, "plugins_center");
            let wings = effective::<Option<(Vec<String>, Vec<String>)>>(namespace, "plugins_wings");
            if enable {
                let mut new = center.flatten().unwrap_or_default();
                if !new.iter().any(|applet| applet == id)
                    && !wings
                        .as_ref()
                        .and_then(Option::as_ref)
                        .is_some_and(|(left, right)| {
                            left.iter().chain(right).any(|applet| applet == id)
                        })
                {
                    new.push(id.to_owned());
                    changes.push(self.change(&center_key, Some(ron::to_string(&Some(new))?))?);
                }
            } else {
                if let Some(mut center) = center.flatten()
                    && center.iter().any(|applet| applet == id)
                {
                    center.retain(|applet| applet != id);
                    changes.push(self.change(&center_key, Some(ron::to_string(&Some(center))?))?);
                }
                if let Some((mut left, mut right)) = wings.flatten()
                    && left.iter().chain(&right).any(|applet| applet == id)
                {
                    left.retain(|applet| applet != id);
                    right.retain(|applet| applet != id);
                    changes.push(
                        self.change(&wings_key, Some(ron::to_string(&Some((left, right)))?))?,
                    );
                }
            }
        }
        Ok(changes)
    }

    pub fn apply(&self, changes: &[Change]) -> Result<()> {
        if changes.is_empty() {
            return Ok(());
        }
        fs::create_dir_all(&self.history)?;
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.history.join("transaction.lock"))?;
        lock.try_lock()?;
        let mut original = BTreeMap::new();
        for change in changes {
            validate(&change.key, change.after.as_deref())?;
            if self.read(&change.key)? != change.before {
                return Err("A setting changed after the preview. Generate a new preview.".into());
            }
            if original
                .insert(change.key.clone(), change.before.clone())
                .is_some()
            {
                return Err("A setting occurs twice in this preview".into());
            }
        }
        let snapshot = Snapshot {
            version: 1,
            values: original,
        };
        let since_epoch = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
        write_new(
            &self
                .history
                .join(format!("{:020}.json", since_epoch.as_nanos())),
            &serde_json::to_vec_pretty(&snapshot)?,
        )?;
        for (index, change) in changes.iter().enumerate() {
            if let Err(err) = self.write(&change.key, change.after.as_deref()) {
                for done in changes[..=index].iter().rev() {
                    if let Err(rollback) = self.write(&done.key, done.before.as_deref()) {
                        return Err(format!("Write failed ({err}) and rollback failed ({rollback}). See backup history.").into());
                    }
                }
                return Err(err);
            }
        }
        Ok(())
    }

    fn path(&self, key: &str) -> Result<PathBuf> {
        let (namespace, field) = allowed_key(key)?;
        let root = self.config.join("cosmic");
        let namespace_path = root.join(namespace);
        let dir = namespace_path.join("v1");
        let file = dir.join(field);
        for path in [&root, &namespace_path, &dir, &file] {
            match fs::symlink_metadata(path) {
                Ok(info) if info.is_symlink() => {
                    return Err("A managed settings path is a symbolic link".into());
                }
                Ok(_) => {}
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                Err(err) => return Err(err.into()),
            }
        }
        Ok(file)
    }

    fn read(&self, key: &str) -> Result<Option<String>> {
        match read_bounded(&self.path(key)?) {
            Ok(value) => {
                validate(key, Some(&value))?;
                Ok(Some(value))
            }
            Err(err)
                if err
                    .downcast_ref::<io::Error>()
                    .is_some_and(|e| e.kind() == io::ErrorKind::NotFound) =>
            {
                Ok(None)
            }
            Err(err) => Err(err),
        }
    }

    fn write(&self, key: &str, value: Option<&str>) -> Result<()> {
        let path = self.path(key)?;
        let dir = path.parent().ok_or("Malformed settings path")?;
        if let Some(value) = value {
            fs::create_dir_all(dir)?;
            let mut temp = tempfile::NamedTempFile::new_in(dir)?;
            temp.write_all(value.as_bytes())?;
            temp.as_file().sync_all()?;
            temp.persist(path)?;
        } else if let Err(err) = fs::remove_file(path)
            && err.kind() != io::ErrorKind::NotFound
        {
            return Err(err.into());
        }
        Ok(())
    }
}

fn keys() -> impl Iterator<Item = (&'static str, &'static str)> {
    [
        (APP_ID, "network"),
        (APP_ID, "auto_check"),
        (BATTERY, "show_percentage"),
        (PANEL, "entries"),
    ]
    .into_iter()
    .chain([PANEL_DEFAULT, DOCK].into_iter().flat_map(|name| {
        [
            "anchor",
            "size",
            "opacity",
            "spacing",
            "plugins_center",
            "plugins_wings",
        ]
        .into_iter()
        .map(move |key| (name, key))
    }))
}

fn allowed_key(key: &str) -> Result<(&str, &str)> {
    let (namespace, field) = key.split_once('/').ok_or("Malformed setting name")?;
    keys()
        .any(|(name, entry)| name == namespace && entry == field)
        .then_some((namespace, field))
        .ok_or_else(|| "Setting is outside the backup scope".into())
}

fn validate(key: &str, value: Option<&str>) -> Result<()> {
    let (_, field) = allowed_key(key)?;
    let Some(value) = value else {
        return Ok(());
    };
    if value.len() > 4096 {
        return Err("Setting exceeds the size limit".into());
    }
    let labels = |list: &[String]| {
        list.len() <= 128
            && list.iter().all(|label| {
                !label.is_empty()
                    && label.len() <= 128
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
            })
    };
    let valid = match field {
        "network" => ron::from_str::<NetworkSettings>(value)?.valid(),
        "auto_check" | "show_percentage" => ron::from_str::<bool>(value).is_ok(),
        "anchor" => matches!(value.trim(), "Top" | "Bottom" | "Left" | "Right"),
        "size" => matches!(value.trim(), "XS" | "S" | "M" | "L" | "XL"),
        "opacity" => (0.0..=1.0).contains(&ron::from_str::<f32>(value)?),
        "spacing" => ron::from_str::<u32>(value)? <= 128,
        "entries" => labels(&ron::from_str::<Vec<String>>(value)?),
        "plugins_center" => {
            ron::from_str::<Option<Vec<String>>>(value)?.is_none_or(|list| labels(&list))
        }
        "plugins_wings" => ron::from_str::<Option<(Vec<String>, Vec<String>)>>(value)?
            .is_none_or(|(left, right)| labels(&left) && labels(&right)),
        _ => false,
    };
    valid
        .then_some(())
        .ok_or_else(|| "Invalid value for a managed setting".into())
}

fn read_bounded(path: &Path) -> Result<String> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES as u64 {
        return Err("Expected a regular backup or configuration file within the size limit".into());
    }
    let mut raw = String::new();
    File::open(path)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_string(&mut raw)?;
    if raw.len() > MAX_BYTES {
        return Err("Configuration file exceeds the size limit".into());
    }
    Ok(raw)
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path)?;
    Ok(())
}

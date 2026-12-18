// SPDX-License-Identifier: GPL-3.0-or-later

use essentials_core::{
    APP_ID,
    backup::{BATTERY, PANEL, Preset, Store},
    desktop::{Kind, Shortcut, managed_shortcuts},
};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
};

fn fixture() -> (tempfile::TempDir, Store, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    let store = Store::new(config.clone(), dir.path().join("history"));
    (dir, store, config)
}

fn native_path(config: &Path, namespace: &str, key: &str) -> PathBuf {
    config.join("cosmic").join(namespace).join("v1").join(key)
}

#[test]
fn previews_backup_undo_and_import_without_overwriting_other_files() {
    let (dir, store, config) = fixture();
    let key = format!("{BATTERY}/show_percentage");
    let secret = config.join("unrelated-token");
    fs::create_dir_all(&config).unwrap();
    fs::write(&secret, "private token").unwrap();
    let change = store.change(&key, Some("true".into())).unwrap();
    let path = native_path(&config, BATTERY, "show_percentage");
    assert!(!path.exists());
    store.apply(&[change]).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "true");
    let backup = dir.path().join("export.json");
    store.export(&backup).unwrap();
    assert!(store.export(&backup).is_err());
    assert!(
        !fs::read_to_string(&backup)
            .unwrap()
            .contains("private token")
    );

    let history = store.history().unwrap();
    assert_eq!(history.len(), 1);
    let undo = store.preview_import(&history[0]).unwrap();
    assert_eq!(undo[0].before.as_deref(), Some("true"));
    assert!(undo[0].after.is_none());
    store.apply(&undo).unwrap();
    assert!(!path.exists());
    store
        .apply(&store.preview_import(&backup).unwrap())
        .unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), "true");
    assert_eq!(fs::read_to_string(secret).unwrap(), "private token");
}

#[test]
fn rejects_stale_previews_unmanaged_keys_and_symlink_destinations() {
    let (dir, store, config) = fixture();
    let path = native_path(&config, APP_ID, "auto_check");
    let key = format!("{APP_ID}/auto_check");
    let stale = store.change(&key, Some("true".into())).unwrap();
    store
        .apply(&[store.change(&key, Some("false".into())).unwrap()])
        .unwrap();
    assert!(store.apply(&[stale]).is_err());
    let import = dir.path().join("import.json");
    fs::write(
        &import,
        r#"{"version":1,"values":{"../../unrelated/config":"false"}}"#,
    )
    .unwrap();
    assert!(store.preview_import(&import).is_err());
    fs::remove_file(&path).unwrap();
    symlink(&import, &path).unwrap();
    assert!(store.change(&key, Some("true".into())).is_err());
}

#[test]
fn layout_preset_preserves_unrecognized_panel_entries_and_applet_lists() {
    let (_, store, config) = fixture();
    let entries = native_path(&config, PANEL, "entries");
    let dock_plugins = native_path(&config, "com.system76.CosmicPanel.Dock", "plugins_center");
    fs::create_dir_all(entries.parent().unwrap()).unwrap();
    fs::create_dir_all(dock_plugins.parent().unwrap()).unwrap();
    fs::write(&entries, r#"["Panel","Dock","ExtraPanel"]"#).unwrap();
    fs::write(&dock_plugins, r#"Some(["org.example.CustomApplet"])"#).unwrap();
    let changes = store.preview_preset(Preset::Classic).unwrap();
    assert_eq!(
        changes[0].after.as_deref(),
        Some(r#"["Panel","ExtraPanel"]"#)
    );
    store.apply(&changes).unwrap();
    assert_eq!(
        fs::read_to_string(&dock_plugins).unwrap(),
        r#"Some(["org.example.CustomApplet"])"#
    );
}

#[test]
fn desktop_shortcut_round_trip_preserves_path_and_avoids_collisions() {
    let dir = tempfile::tempdir().unwrap();
    let desktop = dir.path().join("Desktop");
    let target = dir.path().join("A % file.txt");
    fs::write(&target, "example").unwrap();
    let mut shortcut = Shortcut {
        kind: Kind::File,
        name: "A file".into(),
        icon: "text-x-generic".into(),
        input: target.to_string_lossy().into_owned(),
    };
    let path = shortcut.save(&desktop, None).unwrap();
    let second = shortcut.save(&desktop, None).unwrap();
    assert_ne!(path, second);
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let listed = managed_shortcuts(&desktop);
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].1.input, shortcut.input);
    shortcut.name = "Edited name".into();
    shortcut.save(&desktop, Some(&path)).unwrap();
    assert!(
        managed_shortcuts(&desktop)
            .iter()
            .any(|(_, shortcut)| shortcut.name == "Edited name")
    );

    let malicious = Shortcut {
        kind: Kind::Url,
        input: "file:///etc/passwd".into(),
        ..shortcut
    };
    assert!(malicious.save(&desktop, None).is_err());
}

// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::PathBuf,
    process::Command,
};
use wayland_client::{
    Connection,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry,
};

#[derive(Debug, Clone, Default)]
pub struct Platform {
    pub os: String,
    pub cosmic: Option<String>,
    pub settings_pages: BTreeSet<String>,
    pub protocols: BTreeMap<String, u32>,
    pub services: BTreeSet<String>,
    pub battery_percentage: bool,
}

impl Platform {
    pub fn detect() -> Self {
        let os = fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|release| {
                release.lines().find_map(|line| {
                    line.strip_prefix("PRETTY_NAME=")
                        .map(|value| value.trim_matches(['"', '\'']).to_owned())
                })
            })
            .unwrap_or_else(|| "Linux".into());
        let cosmic = Command::new("cosmic-settings")
            .arg("--version")
            .output()
            .ok()
            .filter(|result| result.status.success())
            .map(|result| String::from_utf8_lossy(&result.stdout).trim().to_owned())
            .filter(|version| !version.is_empty());
        let settings_pages = Command::new("cosmic-settings")
            .arg("--help")
            .output()
            .ok()
            .filter(|result| result.status.success())
            .map(|result| {
                String::from_utf8_lossy(&result.stdout)
                    .lines()
                    .skip_while(|line| *line != "Commands:")
                    .skip(1)
                    .take_while(|line| !line.is_empty())
                    .filter_map(|line| line.split_whitespace().next().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let protocols = Connection::connect_to_env()
            .ok()
            .and_then(|connection| registry_queue_init::<Registry>(&connection).ok())
            .map(|(globals, _)| {
                globals.contents().with_list(|list| {
                    list.iter()
                        .map(|global| (global.interface.clone(), global.version))
                        .collect()
                })
            })
            .unwrap_or_default();
        let battery_percentage = find_program("cosmic-applet-battery")
            .and_then(|path| fs::read(path).ok())
            .is_some_and(|binary| String::from_utf8_lossy(&binary).contains("show_percentage"));
        Self {
            os,
            cosmic,
            settings_pages,
            protocols,
            services: BTreeSet::new(),
            battery_percentage,
        }
    }

    pub fn show_desktop(&self) -> bool {
        self.protocols.get("zcosmic_toplevel_info_v1").unwrap_or(&0) >= &3
            && self.protocols.contains_key("ext_foreign_toplevel_list_v1")
            && self.protocols.contains_key("zcosmic_toplevel_manager_v1")
            && self.protocols.contains_key("ext_workspace_manager_v1")
    }

    pub async fn service_names() -> crate::Result<BTreeSet<String>> {
        let connection = zbus::Connection::system().await?;
        let bus = zbus::fdo::DBusProxy::new(&connection).await?;
        let mut services: BTreeSet<_> = bus
            .list_names()
            .await?
            .into_iter()
            .filter(|name| !name.as_str().starts_with(':'))
            .map(|name| name.to_string())
            .collect();
        services.extend(
            bus.list_activatable_names()
                .await?
                .into_iter()
                .map(|name| name.to_string()),
        );
        Ok(services)
    }
}

pub fn find_program(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|path| path.is_file())
}

struct Registry;

impl wayland_client::Dispatch<wl_registry::WlRegistry, GlobalListContents> for Registry {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &wayland_client::QueueHandle<Self>,
    ) {
    }
}

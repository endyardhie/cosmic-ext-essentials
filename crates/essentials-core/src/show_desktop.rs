// SPDX-License-Identifier: GPL-3.0-or-later

use cosmic_client_toolkit::{
    cosmic_protocols::{
        toplevel_info::v1::client::zcosmic_toplevel_handle_v1::State as WindowState,
        toplevel_management::v1::client::zcosmic_toplevel_manager_v1::ZcosmicToplelevelManagementCapabilitiesV1 as Capability,
    },
    sctk::{
        self,
        output::{OutputHandler, OutputState},
        registry::{ProvidesRegistryState, RegistryState},
    },
    toplevel_info::{ToplevelInfoHandler, ToplevelInfoState},
    toplevel_management::{ToplevelManagerHandler, ToplevelManagerState},
    wayland_protocols::ext::{
        foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
        workspace::v1::client::ext_workspace_handle_v1::State as WorkspaceFlags,
    },
    workspace::{WorkspaceHandler, WorkspaceState},
};
use std::{
    collections::BTreeSet,
    env, fs,
    os::unix::{fs::MetadataExt, net::UnixStream},
    path::PathBuf,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Proxy, QueueHandle, WEnum, globals::registry_queue_init, protocol::wl_output,
};

#[derive(Clone, Copy, Debug)]
pub enum Outcome {
    Hidden(usize),
    Restored(usize),
}

pub fn toggle() -> crate::Result<Outcome> {
    let runtime =
        PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or("No Wayland runtime directory")?);
    let display = env::var_os("WAYLAND_DISPLAY").ok_or("No Wayland display")?;
    let display_path = runtime.join(display);
    let socket = fs::metadata(&display_path)?;
    let dir = runtime.join(crate::APP_ID);
    fs::create_dir_all(&dir)?;
    let stem = format!(
        "desktop-{}-{}-{}",
        socket.ino(),
        socket.ctime(),
        socket.ctime_nsec()
    );
    let file = dir.join(format!("{stem}.json"));
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(format!("{stem}.lock")))?;
    lock.try_lock()?;
    let mut records: BTreeSet<String> = match fs::read(&file) {
        Ok(data) if data.len() <= 128 * 1024 => serde_json::from_slice(&data)?,
        Ok(_) => return Err("Show Desktop session state exceeds the size limit".into()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => BTreeSet::new(),
        Err(err) => return Err(err.into()),
    };
    // The panel's WAYLAND_SOCKET is for the applet surface, not window management.
    let conn = Connection::from_socket(UnixStream::connect(display_path)?)?;
    let (globals, mut queue) = registry_queue_init(&conn)?;
    let qh = queue.handle();
    let registry = RegistryState::new(&globals);
    let info =
        ToplevelInfoState::try_new(&registry, &qh).ok_or("COSMIC window listing is unavailable")?;
    if info
        .cosmic_toplevel_info
        .as_ref()
        .is_none_or(|info| info.version() < 3)
    {
        return Err("COSMIC workspace membership is unavailable".into());
    }
    let mut client = Client {
        output: OutputState::new(&globals, &qh),
        workspaces: WorkspaceState::new(&registry, &qh),
        manager: ToplevelManagerState::try_new(&registry, &qh)
            .ok_or("COSMIC window management is unavailable")?,
        info,
        registry,
        minimize: false,
        info_ready: false,
    };
    queue.roundtrip(&mut client)?;
    // COSMIC publishes initial window state on a later event-loop iteration.
    let deadline = Instant::now() + Duration::from_millis(320);
    while Instant::now() < deadline {
        queue.roundtrip(&mut client)?;
        let active_workspace = client
            .workspaces
            .workspaces()
            .any(|workspace| workspace.state.contains(WorkspaceFlags::Active));
        if client.info_ready && active_workspace {
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    if !client.minimize {
        return Err("The compositor does not advertise window minimization".into());
    }
    let mut active = client
        .workspaces
        .workspaces()
        .filter(|w| w.state.contains(WorkspaceFlags::Active));
    let workspace = active
        .next()
        .ok_or("No active workspace was reported")?
        .clone();
    if active.next().is_some() {
        return Err("Show Desktop requires a single active workspace. Use spanning workspaces on multiple displays.".into());
    }
    drop(active);
    let minimized = |window: &cosmic_client_toolkit::toplevel_info::ToplevelInfo| {
        window.state.contains(&WindowState::Minimized)
    };
    // Toplevel identifiers survive reconnects even for dynamic workspaces without an ID.
    let still_minimized: BTreeSet<_> = client
        .info
        .toplevels()
        .filter(|window| minimized(window))
        .map(|window| window.identifier.as_str())
        .collect();
    records.retain(|identifier| still_minimized.contains(identifier.as_str()));
    let local: Vec<_> = client
        .info
        .toplevels()
        .filter(|window| {
            window.workspace.len() == 1
                && window.workspace.contains(&workspace.handle)
                && !window.identifier.is_empty()
                && !window.state.contains(&WindowState::Sticky)
        })
        .filter_map(|window| {
            Some((
                window.identifier.clone(),
                window.cosmic_toplevel.clone()?,
                minimized(window),
            ))
        })
        .collect();
    let manager = &client.manager.manager;
    let restore = local
        .iter()
        .any(|(id, _, hidden)| *hidden && records.contains(id));
    let mut count = 0;
    let outcome = if restore {
        for (id, handle, hidden) in &local {
            if *hidden && records.remove(id) {
                manager.unset_minimized(handle);
                count += 1;
            }
        }
        queue.roundtrip(&mut client)?;
        save(&file, &records)?;
        Outcome::Restored(count)
    } else {
        records.extend(
            local
                .iter()
                .filter(|(_, _, hidden)| !hidden)
                .map(|(id, _, _)| id.clone()),
        );
        save(&file, &records)?;
        for (_, handle, hidden) in &local {
            if !hidden {
                manager.set_minimized(handle);
                count += 1;
            }
        }
        queue.roundtrip(&mut client)?;
        Outcome::Hidden(count)
    };
    Ok(outcome)
}

fn save(path: &std::path::Path, records: &BTreeSet<String>) -> crate::Result<()> {
    let mut file =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing session state directory")?)?;
    serde_json::to_writer(file.as_file_mut(), records)?;
    file.persist(path)?;
    Ok(())
}

struct Client {
    registry: RegistryState,
    output: OutputState,
    workspaces: WorkspaceState,
    manager: ToplevelManagerState,
    info: ToplevelInfoState,
    minimize: bool,
    info_ready: bool,
}

impl ProvidesRegistryState for Client {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    sctk::registry_handlers!(OutputState);
}

impl OutputHandler for Client {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl WorkspaceHandler for Client {
    fn workspace_state(&mut self) -> &mut WorkspaceState {
        &mut self.workspaces
    }
    fn done(&mut self) {}
}

impl ToplevelInfoHandler for Client {
    fn toplevel_info_state(&mut self) -> &mut ToplevelInfoState {
        &mut self.info
    }
    fn info_done(&mut self, _: &Connection, _: &QueueHandle<Self>) {
        self.info_ready = true;
    }
    fn new_toplevel(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &ExtForeignToplevelHandleV1,
    ) {
    }
    fn update_toplevel(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &ExtForeignToplevelHandleV1,
    ) {
    }
    fn toplevel_closed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &ExtForeignToplevelHandleV1,
    ) {
    }
}

impl ToplevelManagerHandler for Client {
    fn toplevel_manager_state(&mut self) -> &mut ToplevelManagerState {
        &mut self.manager
    }
    fn capabilities(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        capabilities: Vec<WEnum<Capability>>,
    ) {
        self.minimize = capabilities.contains(&WEnum::Value(Capability::Minimize));
    }
}

sctk::delegate_registry!(Client);
sctk::delegate_output!(Client);
cosmic_client_toolkit::delegate_workspace!(Client);
cosmic_client_toolkit::delegate_toplevel_info!(Client);
cosmic_client_toolkit::delegate_toplevel_manager!(Client);

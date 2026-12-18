// SPDX-License-Identifier: GPL-3.0-or-later

use cosmic::{
    Core,
    iced::{
        Length, Subscription,
        widget::scrollable::{RelativeOffset, snap_to},
    },
    prelude::*,
    widget::{self, icon, nav_bar, settings},
};
use essentials_core::{
    APP_ID,
    backup::{self, Change, NetworkSettings, Preset, Store},
    desktop::{self, Entry, Kind, Shortcut},
    hardware::Hardware,
    network::Unit,
    platform::Platform,
    show_desktop, updates,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    process::Command,
    sync::OnceLock,
    time::Duration,
};

const SETTINGS_SCROLL: &str = "essentials-settings";

pub fn tr(en: &'static str, id: &'static str) -> &'static str {
    static INDONESIAN: OnceLock<bool> = OnceLock::new();
    if *INDONESIAN.get_or_init(|| {
        ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|key| std::env::var(key).ok())
            .find(|value| !value.is_empty())
            .is_some_and(|value| value.split([':', '.', '_', '-']).next() == Some("id"))
    }) {
        id
    } else {
        en
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Desktop,
    Panel,
    Appearance,
    Hardware,
    System,
    Applets,
    Backup,
    Updates,
    About,
}

impl Page {
    const ALL: [Self; 10] = [
        Self::Overview,
        Self::Desktop,
        Self::Panel,
        Self::Appearance,
        Self::Hardware,
        Self::System,
        Self::Applets,
        Self::Backup,
        Self::Updates,
        Self::About,
    ];

    pub fn from_arg(value: &str) -> Option<Self> {
        match value {
            "overview" => Some(Self::Overview),
            "desktop" => Some(Self::Desktop),
            "panel" => Some(Self::Panel),
            "appearance" => Some(Self::Appearance),
            "hardware" => Some(Self::Hardware),
            "system" => Some(Self::System),
            "applets" => Some(Self::Applets),
            "backup" => Some(Self::Backup),
            "updates" => Some(Self::Updates),
            "about" => Some(Self::About),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => tr("Overview", "Ringkasan"),
            Self::Desktop => "Desktop",
            Self::Panel => tr("Panel & Dock", "Panel & Dok"),
            Self::Appearance => tr("Appearance", "Tampilan"),
            Self::Hardware => tr("Hardware", "Perangkat keras"),
            Self::System => tr("System", "Sistem"),
            Self::Applets => tr("Applets", "Aplet"),
            Self::Backup => tr("Backup & Restore", "Cadangkan & Pulihkan"),
            Self::Updates => tr("Updates", "Pembaruan"),
            Self::About => tr("About", "Tentang"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Overview => "view-grid-symbolic",
            Self::Desktop => "user-desktop-symbolic",
            Self::Panel => "preferences-panel-symbolic",
            Self::Appearance => "preferences-desktop-wallpaper-symbolic",
            Self::Hardware => "computer-symbolic",
            Self::System => "applications-system-symbolic",
            Self::Applets => "application-x-addon-symbolic",
            Self::Backup => "document-save-symbolic",
            Self::Updates => "software-update-available-symbolic",
            Self::About => "help-about-symbolic",
        }
    }

    pub fn keywords(self) -> &'static str {
        match self {
            Self::Overview => "OS COSMIC Wayland capability architecture",
            Self::Desktop => {
                "shortcut show desktop hot corner workspace pintasan sudut ruang kerja"
            }
            Self::Panel => {
                "network speed battery percentage preset tray applet baterai jaringan tata letak"
            }
            Self::Appearance => {
                "night light dark theme accent icons font animation tema malam ikon aksen"
            }
            Self::Hardware => {
                "screen brightness keyboard backlight temperature sensors charge layar kecerahan suhu"
            }
            Self::System => {
                "login greetd startup app clipboard editor memory memory CPU masuk papan klip memori"
            }
            Self::Applets => "installed external bundled Minimon instal aplet",
            Self::Backup => {
                "backup history import export undo restore cadangan impor ekspor riwayat"
            }
            Self::Updates => "GitHub release version package SHA checksum versi rilis",
            Self::About => "license source author lisensi pengembang",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Page(Page),
    Search(String),
    Filter(String),
    Settings(&'static str),
    DesktopEntry(PathBuf),
    Url(&'static str),
    Refresh,
    Detected(Box<Detected>),
    Services(BTreeSet<String>),
    ShowDesktop,
    Status(String),
    Battery(bool),
    Applet(String, bool),
    Preset(Preset),
    Apply,
    Cancel,
    Unit(Unit),
    Interface(String),
    Interval(String),
    SaveNetwork,
    ChooseApp(usize),
    NewShortcut(Kind),
    EditShortcut(usize),
    Name(String),
    Icon(String),
    Target(String),
    PreviewShortcut,
    SaveShortcut,
    Brightness(usize, u32),
    ApplyBrightness(usize),
    BackupPath(String),
    Export,
    Import,
    Restore(PathBuf),
    Defaults,
    Check,
    Checked(Result<Option<updates::Release>, String>),
    Download,
    DownloadPath(String),
    AutoCheck(bool),
    ScheduleChecks(bool),
    ScheduleDone(String, Option<bool>),
    TimedCheck,
    ReviewLogin(bool),
    ApplyLogin(bool),
    LoginDone(String),
}

#[derive(Clone, Debug, Default)]
pub struct Detected {
    pub platform: Platform,
    pub hardware: Hardware,
    pub entries: Vec<Entry>,
    pub panel_applets: BTreeMap<String, BTreeSet<String>>,
    pub shortcut_dir: Option<PathBuf>,
    pub shortcuts: Vec<(PathBuf, Shortcut)>,
    pub auto_login: Option<bool>,
    pub scheduled_checks: Option<bool>,
    pub network_interfaces: Vec<String>,
    pub show_battery_percentage: bool,
}

impl Detected {
    pub fn applet_enabled(&self, id: &str) -> bool {
        self.panel_applets
            .values()
            .any(|applets| applets.contains(id))
    }

    pub fn can_toggle_applet(&self, id: &str) -> bool {
        if self.applet_enabled(id) {
            self.panel_applets.iter().all(|(panel, applets)| {
                matches!(panel.as_str(), "Panel" | "Dock") || !applets.contains(id)
            })
        } else {
            self.panel_applets.contains_key("Panel")
        }
    }
}

pub struct Essentials {
    core: Core,
    nav: nav_bar::Model,
    pub page: Page,
    pub search: String,
    pub filter: String,
    pub detected: Option<Box<Detected>>,
    pub status: String,
    pub busy: bool,
    pub pending: Option<Vec<Change>>,
    pub network: NetworkSettings,
    pub interval: String,
    pub shortcut: Option<(Shortcut, Option<PathBuf>)>,
    pub confirm_shortcut: bool,
    pub lights: Vec<u32>,
    pub backup_path: String,
    pub backups: Vec<PathBuf>,
    pub release: Option<updates::Release>,
    pub download_path: String,
    pub auto_check: bool,
    pub confirm_login: Option<bool>,
}

impl cosmic::Application for Essentials {
    type Executor = cosmic::executor::Default;
    type Flags = Page;
    type Message = Message;
    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }
    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }
    fn nav_model(&self) -> Option<&nav_bar::Model> {
        Some(&self.nav)
    }
    fn on_nav_select(&mut self, id: nav_bar::Id) -> Task<cosmic::Action<Message>> {
        if let Some(page) = self.nav.data::<Page>(id).copied() {
            self.navigate(page);
            return self.window_title();
        }
        Task::none()
    }

    fn init(mut core: Core, page: Page) -> (Self, Task<cosmic::Action<Message>>) {
        core.set_header_title("COSMIC Essentials".into());
        let mut nav = nav_bar::Model::default();
        for entry in Page::ALL {
            let item = nav
                .insert()
                .text(entry.label())
                .data(entry)
                .icon(icon::from_name(entry.icon()));
            if entry == page {
                item.activate();
            }
        }
        let network = NetworkSettings::load();
        let storage = Store::for_user().ok();
        let auto_check = backup::effective(APP_ID, "auto_check").unwrap_or(false);
        let mut app = Self {
            core,
            nav,
            page,
            search: String::new(),
            filter: String::new(),
            detected: None,
            status: String::new(),
            pending: None,
            busy: false,
            interval: network.seconds.to_string(),
            network,
            shortcut: None,
            confirm_shortcut: false,
            lights: Vec::new(),
            backup_path: String::new(),
            backups: storage
                .and_then(|store| store.history().ok())
                .unwrap_or_default(),
            release: updates::cached(),
            download_path: std::env::var("HOME").unwrap_or_default(),
            auto_check,
            confirm_login: None,
        };
        let title = app.window_title();
        let detect = load();
        let check = if auto_check { check() } else { Task::none() };
        (app, Task::batch([title, detect, check]))
    }

    fn header_start(&self) -> Vec<Element<'_, Message>> {
        vec![
            widget::text_input(tr("Search settings", "Cari pengaturan"), &self.search)
                .on_input(Message::Search)
                .width(Length::Fixed(240.0))
                .into(),
        ]
    }

    fn view(&self) -> Element<'_, Message> {
        let mut content = widget::Column::new()
            .spacing(20)
            .width(Length::Fill)
            .push_maybe(
                (self.page != Page::Overview || !self.search.is_empty())
                    .then(|| widget::text::title1(self.page.label())),
            );
        if !self.status.is_empty() {
            content = content.push(settings::section().add(info(&self.status, "")));
        }
        if let Some(pending) = &self.pending {
            let preview = settings::section()
                .title(tr(
                    "Review configuration changes",
                    "Tinjau perubahan konfigurasi",
                ))
                .extend(pending.iter().map(|change| {
                    settings::item::builder(&change.key)
                        .description(format!(
                            "{} → {}",
                            change.before.as_deref().unwrap_or(tr("Default", "Bawaan")),
                            change.after.as_deref().unwrap_or(tr("Default", "Bawaan"))
                        ))
                        .control(widget::Space::new())
                }))
                .add(self.confirm_row(Message::Apply, tr("Apply changes", "Terapkan perubahan")));
            content = content.push(preview);
        }
        content = if self.search.trim().is_empty() {
            content.push(crate::pages::view(self))
        } else {
            let query = self.search.trim().to_lowercase();
            let matches = Page::ALL.into_iter().filter(|page| {
                format!("{} {}", page.label(), page.keywords())
                    .to_lowercase()
                    .contains(&query)
            });
            content.push(
                settings::section()
                    .title(tr("Search results", "Hasil pencarian"))
                    .extend(matches.map(|page| {
                        control(
                            page.label(),
                            "",
                            tr("Open", "Buka"),
                            Some(Message::Page(page)),
                        )
                    })),
            )
        };
        widget::scrollable(
            widget::container(content.max_width(850))
                .padding(28)
                .width(Length::Fill)
                .align_x(cosmic::iced::alignment::Horizontal::Center),
        )
        .id(SETTINGS_SCROLL)
        .height(Length::Fill)
        .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = Vec::new();
        if self.auto_check {
            subscriptions.push(
                cosmic::iced::time::every(Duration::from_secs(86400)).map(|_| Message::TimedCheck),
            );
        }
        Subscription::batch(subscriptions)
    }

    fn update(&mut self, message: Message) -> Task<cosmic::Action<Message>> {
        let result = self.handle(message);
        match result {
            Ok(task) => task,
            Err(err) => {
                self.status = err.to_string();
                self.busy = false;
                Task::none()
            }
        }
    }
}

impl Essentials {
    fn window_title(&mut self) -> Task<cosmic::Action<Message>> {
        self.core.main_window_id().map_or_else(Task::none, |id| {
            self.set_window_title(format!("COSMIC Essentials — {}", self.page.label()), id)
        })
    }

    fn navigate(&mut self, page: Page) {
        self.page = page;
        let item = self
            .nav
            .iter()
            .find(|id| self.nav.data::<Page>(*id) == Some(&page));
        if let Some(id) = item {
            self.nav.activate(id);
        }
        self.search.clear();
        self.filter.clear();
    }

    pub fn compact_layout(&self) -> bool {
        self.core.is_condensed()
    }

    pub fn confirm_row(&self, apply: Message, label: &'static str) -> Element<'_, Message> {
        widget::Row::new()
            .spacing(8)
            .push(widget::button::suggested(label).on_press(apply))
            .push(widget::button::standard(tr("Cancel", "Batal")).on_press(Message::Cancel))
            .into()
    }

    fn handle(
        &mut self,
        message: Message,
    ) -> essentials_core::Result<Task<cosmic::Action<Message>>> {
        let store = Store::for_user;
        match message {
            Message::Page(page) => {
                self.navigate(page);
                return Ok(self.window_title());
            }
            Message::Search(value) => self.search = value,
            Message::Filter(value) => self.filter = value,
            Message::Settings(page) => {
                Command::new("cosmic-settings").arg(page).spawn()?;
            }
            Message::DesktopEntry(path) => {
                Command::new("gio").arg("launch").arg(path).spawn()?;
            }
            Message::Url(url) => {
                Command::new("gio").args(["open", url]).spawn()?;
            }
            Message::Refresh => return Ok(load()),
            Message::Detected(value) => {
                self.lights = value
                    .hardware
                    .lights
                    .iter()
                    .map(|light| light.percentage())
                    .collect();
                self.detected = Some(value);
            }
            Message::Services(services) => {
                if let Some(detected) = &mut self.detected {
                    detected.platform.services = services;
                }
            }
            Message::ShowDesktop if !self.busy => {
                self.busy = true;
                return Ok(blocking(|| match show_desktop::toggle() {
                    Ok(show_desktop::Outcome::Hidden(count)) => Message::Status(format!(
                        "{} {count}",
                        tr("Windows minimized", "Jendela diminimalkan")
                    )),
                    Ok(show_desktop::Outcome::Restored(count)) => Message::Status(format!(
                        "{} {count}",
                        tr("Windows restored", "Jendela dipulihkan")
                    )),
                    Err(err) => Message::Status(err.to_string()),
                }));
            }
            Message::Status(status) => {
                self.status = status;
                self.busy = false;
            }
            Message::Applet(id, enable) => {
                self.preview(store()?.preview_applet(&id, enable)?);
                return Ok(snap_to(
                    widget::Id::new(SETTINGS_SCROLL),
                    RelativeOffset {
                        x: None,
                        y: Some(0.0),
                    },
                ));
            }
            Message::Battery(enabled) => self.preview(vec![store()?.change(
                &format!("{}/show_percentage", backup::BATTERY),
                Some(enabled.to_string()),
            )?]),
            Message::Preset(preset) => self.preview(store()?.preview_preset(preset)?),
            Message::Apply => {
                if let Some(changes) = &self.pending {
                    Store::apply(&store()?, changes)?;
                    self.pending = None;
                    self.status = tr(
                        "Configuration saved. A backup was created.",
                        "Konfigurasi disimpan. Cadangan telah dibuat.",
                    )
                    .into();
                    self.backups = store()?.history()?;
                    self.network = NetworkSettings::load();
                    self.interval = self.network.seconds.to_string();
                    self.auto_check = backup::effective(APP_ID, "auto_check").unwrap_or(false);
                    return Ok(load());
                }
            }
            Message::Cancel => {
                self.pending = None;
                self.confirm_shortcut = false;
                self.confirm_login = None;
            }
            Message::Unit(unit) => self.network.unit = unit,
            Message::Interface(name) => self.network.interface = name,
            Message::Interval(value) => self.interval = value,
            Message::SaveNetwork => {
                let mut new = self.network.clone();
                new.seconds = self.interval.parse().map_err(|_| {
                    tr(
                        "Enter an interval from 1 to 60 seconds.",
                        "Masukkan interval 1 hingga 60 detik.",
                    )
                })?;
                self.preview(vec![
                    store()?.change(&format!("{APP_ID}/network"), Some(ron::to_string(&new)?))?,
                ]);
            }
            Message::ChooseApp(index) => {
                if let Some(entry) = self
                    .detected
                    .as_ref()
                    .and_then(|state| state.entries.get(index))
                {
                    self.shortcut = Some((Shortcut::from_application(entry), None));
                    self.confirm_shortcut = false;
                }
            }
            Message::NewShortcut(kind) => {
                self.shortcut = Some((
                    Shortcut {
                        kind,
                        name: String::new(),
                        input: String::new(),
                        icon: if kind == Kind::File {
                            "folder".into()
                        } else {
                            "web-browser".into()
                        },
                    },
                    None,
                ));
                self.confirm_shortcut = false;
            }
            Message::EditShortcut(index) => {
                if let Some((path, shortcut)) = self
                    .detected
                    .as_ref()
                    .and_then(|state| state.shortcuts.get(index))
                {
                    self.shortcut = Some((shortcut.clone(), Some(path.clone())));
                    self.confirm_shortcut = false;
                }
            }
            Message::Name(value) => {
                if let Some((shortcut, _)) = &mut self.shortcut {
                    shortcut.name = value;
                }
            }
            Message::Icon(value) => {
                if let Some((shortcut, _)) = &mut self.shortcut {
                    shortcut.icon = value;
                }
            }
            Message::Target(value) => {
                if let Some((shortcut, _)) = &mut self.shortcut {
                    shortcut.input = value;
                }
            }
            Message::PreviewShortcut => self.confirm_shortcut = true,
            Message::SaveShortcut => {
                if let Some((shortcut, path)) = &self.shortcut {
                    let dir = desktop::desktop_dir()?;
                    let saved = shortcut.save(&dir, path.as_deref())?;
                    self.status = format!("{} {}", tr("Saved", "Disimpan"), saved.display());
                    self.shortcut = None;
                    self.confirm_shortcut = false;
                    return Ok(load());
                }
            }
            Message::Brightness(index, level) => {
                if let Some(value) = self.lights.get_mut(index) {
                    *value = level;
                }
            }
            Message::ApplyBrightness(index) if !self.busy => {
                if let Some(light) = self
                    .detected
                    .as_ref()
                    .and_then(|state| state.hardware.lights.get(index))
                    .cloned()
                {
                    let level = self.lights[index];
                    self.busy = true;
                    return Ok(cosmic::task::future(async move {
                        let status = match light.set_percentage(level).await {
                            Ok(()) => tr("Brightness applied", "Kecerahan diterapkan").into(),
                            Err(err) => err.to_string(),
                        };
                        Message::Status(status)
                    }));
                }
            }
            Message::BackupPath(value) => self.backup_path = value,
            Message::Export => {
                store()?.export(&PathBuf::from(&self.backup_path))?;
                self.status = tr("Backup exported", "Cadangan diekspor").into();
            }
            Message::Import => {
                self.preview(store()?.preview_import(&PathBuf::from(&self.backup_path))?)
            }
            Message::Restore(path) => self.preview(store()?.preview_import(&path)?),
            Message::Defaults => self.preview(store()?.defaults()?),
            Message::DownloadPath(value) => self.download_path = value,
            Message::ReviewLogin(enable) => self.confirm_login = Some(enable),
            Message::ApplyLogin(enable) if !self.busy && self.confirm_login == Some(enable) => {
                self.confirm_login = None;
                self.busy = true;
                return Ok(blocking(move || {
                    let result = Command::new("/usr/bin/pkexec")
                        .arg("--disable-internal-agent")
                        .arg(LOGIN_HELPER)
                        .arg(if enable { "enable" } else { "disable" })
                        .output();
                    let status = match result {
                        Ok(output) if output.status.success() => tr(
                            "Automatic login updated for the next boot.",
                            "Masuk otomatis diperbarui untuk boot berikutnya.",
                        )
                        .to_owned(),
                        Ok(output) if !output.stderr.is_empty() => {
                            String::from_utf8_lossy(&output.stderr).trim().to_owned()
                        }
                        Ok(_) => tr(
                            "Authorization was cancelled or denied.",
                            "Otorisasi dibatalkan atau ditolak.",
                        )
                        .to_owned(),
                        Err(err) => err.to_string(),
                    };
                    Message::LoginDone(status)
                }));
            }
            Message::LoginDone(status) => {
                self.status = status;
                self.busy = false;
                return Ok(load());
            }
            Message::ScheduleChecks(enabled) if !self.busy => {
                self.busy = true;
                return Ok(blocking(move || {
                    let action = if enabled { "enable" } else { "disable" };
                    let result = Command::new("systemctl")
                        .args(["--user", action, "--now", UPDATE_TIMER])
                        .output();
                    let status = match result {
                        Ok(output) if output.status.success() && enabled => tr(
                            "Daily update checks enabled.",
                            "Pemeriksaan pembaruan harian diaktifkan.",
                        )
                        .into(),
                        Ok(output) if output.status.success() => tr(
                            "Daily update checks disabled.",
                            "Pemeriksaan pembaruan harian dinonaktifkan.",
                        )
                        .into(),
                        Ok(output) => String::from_utf8_lossy(&output.stderr).trim().to_owned(),
                        Err(err) => err.to_string(),
                    };
                    Message::ScheduleDone(status, scheduled_checks())
                }));
            }
            Message::ScheduleDone(status, enabled) => {
                self.status = status;
                self.busy = false;
                if let Some(detected) = &mut self.detected {
                    detected.scheduled_checks = enabled;
                }
            }
            Message::Check | Message::TimedCheck if !self.busy => {
                self.busy = true;
                self.status = tr("Checking GitHub Releases…", "Memeriksa Rilis GitHub…").into();
                return Ok(check());
            }
            Message::Checked(result) => {
                self.busy = false;
                self.release = result?;
                self.status = match &self.release {
                    Some(release) if release.is_newer() => tr(
                        "A stable update is available.",
                        "Pembaruan stabil tersedia.",
                    ),
                    Some(_) => tr(
                        "You have the latest stable version.",
                        "Anda menggunakan versi stabil terbaru.",
                    ),
                    None => tr(
                        "No stable release is published yet.",
                        "Belum ada rilis stabil yang diterbitkan.",
                    ),
                }
                .into();
            }
            Message::AutoCheck(enabled) => {
                self.preview(vec![store()?.change(
                    &format!("{APP_ID}/auto_check"),
                    Some(enabled.to_string()),
                )?])
            }
            Message::Download if !self.busy => {
                if let Some(release) = self.release.clone() {
                    let destination = PathBuf::from(&self.download_path);
                    self.busy = true;
                    return Ok(cosmic::task::future(async move {
                        let text = match updates::download(&release, &destination).await {
                            Ok(path) => format!(
                                "{} {}",
                                tr(
                                    "Verified package saved to",
                                    "Paket terverifikasi disimpan di"
                                ),
                                path.display()
                            ),
                            Err(err) => err.to_string(),
                        };
                        Message::Status(text)
                    }));
                }
            }
            _ => {}
        }
        Ok(Task::none())
    }

    fn preview(&mut self, changes: Vec<Change>) {
        let changes: Vec<_> = changes
            .into_iter()
            .filter(|change| change.before != change.after)
            .collect();
        if changes.is_empty() {
            self.pending = None;
            self.status = tr(
                "No changes to apply.",
                "Tidak ada perubahan untuk diterapkan.",
            )
            .into();
        } else {
            self.status.clear();
            self.pending = Some(changes);
        }
    }
}

fn blocking(work: impl FnOnce() -> Message + Send + 'static) -> Task<cosmic::Action<Message>> {
    cosmic::task::future(async move {
        tokio::task::spawn_blocking(work)
            .await
            .unwrap_or_else(|err| Message::Status(err.to_string()))
    })
}

fn load() -> Task<cosmic::Action<Message>> {
    let detect = blocking(|| {
        let shortcut_dir = desktop::desktop_dir().ok();
        let shortcuts = shortcut_dir
            .as_deref()
            .map(desktop::managed_shortcuts)
            .unwrap_or_default();
        Message::Detected(Box::new(Detected {
            platform: Platform::detect(),
            hardware: Hardware::detect(),
            panel_applets: desktop::panel_applets(),
            entries: desktop::entries(),
            shortcut_dir,
            shortcuts,
            auto_login: login_state(),
            scheduled_checks: scheduled_checks(),
            network_interfaces: essentials_core::network::interfaces().into_keys().collect(),
            show_battery_percentage: backup::effective(backup::BATTERY, "show_percentage")
                .unwrap_or(false),
        }))
    });
    detect.chain(cosmic::task::future(async {
        Message::Services(Platform::service_names().await.unwrap_or_default())
    }))
}

fn check() -> Task<cosmic::Action<Message>> {
    cosmic::task::future(async {
        let result = async {
            let release = updates::check().await?;
            updates::save_cache(release.as_ref())?;
            Ok::<_, essentials_core::Error>(release)
        }
        .await
        .map_err(|err| err.to_string());
        Message::Checked(result)
    })
}

pub fn control<'a>(
    label: impl Into<std::borrow::Cow<'a, str>>,
    description: impl Into<std::borrow::Cow<'a, str>>,
    action: &'static str,
    message: Option<Message>,
) -> Element<'a, Message> {
    let mut button = widget::button::standard(action);
    if let Some(message) = message {
        button = button.on_press(message);
    }
    settings::item::builder(label)
        .description(description)
        .control(button)
        .into()
}

pub fn info<'a>(
    label: impl Into<std::borrow::Cow<'a, str>>,
    description: impl Into<std::borrow::Cow<'a, str>>,
) -> Element<'a, Message> {
    settings::item::builder(label)
        .description(description)
        .control(widget::Space::new())
        .into()
}

const UPDATE_TIMER: &str = "cosmic-essentials-updates.timer";

fn scheduled_checks() -> Option<bool> {
    if !std::path::Path::new("/usr/lib/systemd/user")
        .join(UPDATE_TIMER)
        .is_file()
    {
        return None;
    }
    let output = Command::new("systemctl")
        .args(["--user", "is-enabled", UPDATE_TIMER])
        .output()
        .ok()?;
    match String::from_utf8_lossy(&output.stdout).trim() {
        "enabled" => Some(true),
        "disabled" => Some(false),
        _ => None,
    }
}

const LOGIN_HELPER: &str = "/usr/lib/cosmic-ext-essentials/cosmic-essentials-greeter";

fn login_state() -> Option<bool> {
    let manager = std::fs::canonicalize("/etc/systemd/system/display-manager.service").ok()?;
    if !std::path::Path::new(LOGIN_HELPER).is_file()
        || !std::path::Path::new("/usr/bin/pkexec").is_file()
        || manager.file_name()?.to_str()? != "cosmic-greeter.service"
    {
        return None;
    }
    let content = std::fs::read_to_string("/etc/greetd/cosmic-greeter.toml").ok()?;
    let config: toml_edit::DocumentMut = content.parse().ok()?;
    if let Some(initial) = config.get("initial_session") {
        let uid = rustix::process::geteuid().as_raw();
        let passwd = Command::new("/usr/bin/getent")
            .args(["passwd", &uid.to_string()])
            .output()
            .ok()?;
        let record = String::from_utf8(passwd.stdout).ok()?;
        let user = record.split(':').next()?;
        if initial.get("user")?.as_str()? != user
            || !matches!(
                initial.get("command")?.as_str()?,
                "start-cosmic" | "/usr/bin/start-cosmic"
            )
        {
            return None;
        }
        Some(true)
    } else {
        Some(false)
    }
}

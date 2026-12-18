// SPDX-License-Identifier: GPL-3.0-or-later

use crate::app::{Detected, Essentials, Message, Page, control, info, tr};
use cosmic::{
    Element,
    iced::{Alignment, Length},
    widget::{self, icon, settings},
};
use essentials_core::{REPOSITORY, backup::Preset, desktop::Kind, network::Unit};
use std::borrow::Cow;

const SHOW_DESKTOP: &str = "io.github.endyardhie.CosmicEssentials.ShowDesktop";
const SYSTEM_MONITOR: &str = "io.github.endyardhie.CosmicEssentials.SystemMonitor";
const NETWORK_SPEED: &str = "io.github.endyardhie.CosmicEssentials.NetworkSpeed";

const LOGO: &[u8] = include_bytes!("../resources/icons/io.github.endyardhie.CosmicEssentials.svg");

pub fn view(app: &Essentials) -> Element<'_, Message> {
    if app.page == Page::Backup {
        return backups(app);
    }
    if app.page == Page::Updates {
        return updates(app);
    }
    if app.page == Page::About {
        return about();
    }
    if app.page == Page::Overview {
        return overview(app);
    }
    let Some(state) = app.detected.as_deref() else {
        return widget::text(tr(
            "Detecting COSMIC and hardware capabilities…",
            "Mendeteksi COSMIC dan perangkat keras…",
        ))
        .into();
    };
    match app.page {
        Page::Desktop => desktop(app, state),
        Page::Panel => panel(app, state),
        Page::Appearance => appearance(state),
        Page::Hardware => hardware_page(app, state),
        Page::System => system(app, state),
        Page::Applets => applets(app, state),
        Page::Overview | Page::Backup | Page::Updates | Page::About => unreachable!(),
    }
}

fn overview(app: &Essentials) -> Element<'_, Message> {
    let categories = [
        (
            Page::Desktop,
            tr(
                "Shortcuts, Show Desktop and workspaces",
                "Pintasan, tampilkan desktop, dan ruang kerja",
            ),
        ),
        (
            Page::Panel,
            tr(
                "Applets, network speed and battery",
                "Aplet, kecepatan jaringan, dan baterai",
            ),
        ),
        (
            Page::Appearance,
            tr("Night Light and themes", "Cahaya malam dan tema"),
        ),
        (
            Page::Hardware,
            tr(
                "Brightness, keyboard and sensors",
                "Kecerahan, keyboard, dan sensor",
            ),
        ),
        (
            Page::System,
            tr(
                "Startup, sign-in and monitoring",
                "Aplikasi awal, masuk, dan pemantauan",
            ),
        ),
        (
            Page::Backup,
            tr(
                "Export and restore settings",
                "Ekspor dan pulihkan pengaturan",
            ),
        ),
    ];
    let header = widget::Row::new()
        .spacing(16)
        .align_y(Alignment::Center)
        .push(icon::icon(icon::from_svg_bytes(LOGO)).size(56))
        .push(
            widget::Column::new()
                .spacing(4)
                .push(widget::text::title1("COSMIC Essentials"))
                .push(widget::text::body(tr(
                    "Desktop customization and utilities",
                    "Penyesuaian desktop dan utilitas",
                ))),
        );
    let card = |(page, description): (Page, &'static str)| {
        let label = if page == Page::Backup {
            tr("Backup", "Cadangan")
        } else {
            page.label()
        };
        let heading = widget::Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(icon::from_name(page.icon()).symbolic(true).size(21).icon())
            .push(widget::text::title4(label));
        let button = widget::button::custom(
            widget::Column::new()
                .spacing(8)
                .push(heading)
                .push(widget::text::body(description)),
        )
        .padding(14)
        .height(Length::Fixed(98.0))
        .width(Length::Fill)
        .class(cosmic::theme::Button::ListItem(
            cosmic::theme::active().cosmic().corner_radii.radius_s,
        ))
        .name(label)
        .on_press(Message::Page(page));
        widget::container(button)
            .width(Length::Fill)
            .class(cosmic::theme::Container::Card)
    };
    let mut cards = widget::Column::new().spacing(10);
    for [first, second] in categories.chunks_exact(2).map(|pair| [pair[0], pair[1]]) {
        cards = if app.compact_layout() {
            cards.push(card(first)).push(card(second))
        } else {
            cards.push(
                widget::Row::new()
                    .spacing(12)
                    .push(card(first))
                    .push(card(second)),
            )
        };
    }
    let mut content = widget::Column::new().spacing(20).push(header).push(cards);
    let Some(state) = app.detected.as_deref() else {
        return content
            .push(widget::text::body(tr(
                "Detecting this device…",
                "Mendeteksi perangkat ini…",
            )))
            .into();
    };
    let system = settings::section()
        .title(tr("This device", "Perangkat ini"))
        .add(info(
            tr("Operating system", "Sistem operasi"),
            &state.platform.os,
        ))
        .add(info(
            "COSMIC",
            state
                .platform
                .cosmic
                .as_deref()
                .unwrap_or(tr("Unavailable", "Tidak tersedia")),
        ))
        .add(info(
            tr("Architecture", "Arsitektur"),
            std::env::consts::ARCH,
        ));
    let supported = |available| {
        if available {
            tr("Available", "Tersedia")
        } else {
            tr("Unsupported", "Tidak didukung")
        }
    };
    let module = |label, available, page| {
        control(
            label,
            supported(available),
            tr("Open", "Buka"),
            Some(Message::Page(page)),
        )
    };
    let modules = settings::section()
        .title(tr("Capabilities", "Kemampuan"))
        .add(module(
            tr("Show Desktop", "Tampilkan desktop"),
            state.platform.show_desktop(),
            Page::Desktop,
        ))
        .add(module(
            tr("Desktop shortcuts", "Pintasan desktop"),
            state.shortcut_dir.is_some(),
            Page::Desktop,
        ))
        .add(module(
            tr("Network speed", "Kecepatan jaringan"),
            !state.network_interfaces.is_empty(),
            Page::Panel,
        ))
        .add(control(
            tr("Battery percentage", "Persentase baterai"),
            if state.platform.battery_percentage && !state.hardware.batteries.is_empty() {
                native_status()
            } else {
                supported(false)
            },
            tr("Open", "Buka"),
            Some(Message::Page(Page::Panel)),
        ))
        .add(module(
            tr("Keyboard backlight", "Lampu latar keyboard"),
            state
                .hardware
                .lights
                .iter()
                .any(|light| light.is_keyboard()),
            Page::Hardware,
        ))
        .add(module(
            tr("Brightness", "Kecerahan"),
            !state.hardware.lights.is_empty(),
            Page::Hardware,
        ));
    let interfaces = settings::section()
        .title(tr("Session interfaces", "Antarmuka sesi"))
        .add(info(
            "Wayland",
            format!(
                "{} {}",
                state.platform.protocols.len(),
                tr("advertised interfaces", "antarmuka tersedia")
            ),
        ))
        .add(info(
            "D-Bus",
            [
                "org.freedesktop.login1",
                "org.freedesktop.UPower",
                "org.freedesktop.PackageKit",
            ]
            .into_iter()
            .filter(|name| state.platform.services.contains(*name))
            .collect::<Vec<_>>()
            .join(" · "),
        ))
        .add(control(
            tr(
                "Hardware and installed applets",
                "Perangkat keras dan aplet terpasang",
            ),
            "",
            tr("Refresh", "Segarkan"),
            Some(Message::Refresh),
        ));
    content = content.push(system).push(modules).push(interfaces);
    content.into()
}

fn desktop<'a>(app: &'a Essentials, state: &'a Detected) -> Element<'a, Message> {
    let native_show = state
        .entries
        .iter()
        .find(|entry| entry.id == "com.system76.CosmicAppletShowDesktop");
    let show = if native_show.is_some() {
        native(
            state,
            tr("Show Desktop", "Tampilkan desktop"),
            "panel-applet",
        )
    } else if state.platform.show_desktop() {
        control(
            tr("Show Desktop", "Tampilkan desktop"),
            tr(
                "Minimize or restore windows on the active workspace.",
                "Minimalkan atau pulihkan jendela di ruang kerja aktif.",
            ),
            tr("Run", "Jalankan"),
            (!app.busy).then_some(Message::ShowDesktop),
        )
    } else {
        info(
            tr("Show Desktop", "Tampilkan desktop"),
            tr(
                "Required COSMIC Wayland protocols are unavailable.",
                "Protokol Wayland COSMIC yang diperlukan tidak tersedia.",
            ),
        )
    };
    let mut workspace =
        settings::section().title(tr("Windows & workspaces", "Jendela & ruang kerja"));
    if native_show.is_none() {
        workspace = workspace.add(applet_setting(
            state,
            SHOW_DESKTOP,
            tr("Show Desktop applet", "Aplet Tampilkan Desktop"),
            tr(
                "Keep a Show Desktop button on the panel.",
                "Tampilkan tombol desktop di panel.",
            ),
            state.platform.show_desktop(),
        ));
    }
    workspace = workspace
        .add(show)
        .add(native(
            state,
            tr("Workspaces & hot corner", "Ruang kerja & sudut aktif"),
            "workspaces",
        ))
        .add(native(
            state,
            tr("Window management", "Pengelolaan jendela"),
            "window-management",
        ));
    if state.platform.show_desktop() && native_show.is_none() {
        workspace = workspace.add(control(
            "Super+D",
            tr(
                "Add a custom shortcut for cosmic-ext-essentials --show-desktop.",
                "Tambahkan pintasan khusus untuk cosmic-ext-essentials --show-desktop.",
            ),
            tr("Keyboard settings", "Pengaturan keyboard"),
            settings_message(state, "keyboard"),
        ));
    }
    let Some(dir) = &state.shortcut_dir else {
        return widget::Column::new()
            .spacing(20)
            .push(workspace)
            .push(
                settings::section()
                    .title(tr("Desktop shortcuts", "Pintasan desktop"))
                    .add(info(
                        tr("XDG Desktop directory", "Direktori Desktop XDG"),
                        tr("Unavailable", "Tidak tersedia"),
                    )),
            )
            .into();
    };
    let managed = settings::section()
        .title(tr("Desktop shortcuts", "Pintasan desktop"))
        .add(info(tr("Destination", "Tujuan"), dir.display().to_string()))
        .add(
            widget::Row::new()
                .spacing(8)
                .push(
                    widget::button::standard(tr("File or folder", "Berkas atau folder"))
                        .on_press(Message::NewShortcut(Kind::File)),
                )
                .push(widget::button::standard("URL").on_press(Message::NewShortcut(Kind::Url))),
        )
        .extend(
            state
                .shortcuts
                .iter()
                .enumerate()
                .map(|(index, (_, shortcut))| {
                    control(
                        &shortcut.name,
                        &shortcut.input,
                        tr("Edit", "Ubah"),
                        Some(Message::EditShortcut(index)),
                    )
                }),
        );
    let mut sections = widget::Column::new()
        .spacing(20)
        .push(workspace)
        .push(managed);
    if let Some((shortcut, replacing)) = &app.shortcut {
        let editor = settings::section()
            .title(tr("Shortcut details", "Rincian pintasan"))
            .add(field(tr("Name", "Nama"), &shortcut.name, Message::Name))
            .add(field(
                tr("Icon name or path", "Nama atau jalur ikon"),
                &shortcut.icon,
                Message::Icon,
            ))
            .add(field(
                tr("Target", "Tujuan"),
                &shortcut.input,
                Message::Target,
            ))
            .add(if app.confirm_shortcut {
                app.confirm_row(
                    Message::SaveShortcut,
                    if replacing.is_some() {
                        tr("Replace shortcut", "Ganti pintasan")
                    } else {
                        tr("Create shortcut", "Buat pintasan")
                    },
                )
            } else {
                widget::button::suggested(tr("Review shortcut", "Tinjau pintasan"))
                    .on_press(Message::PreviewShortcut)
                    .into()
            });
        sections = sections.push(editor);
    }
    let filter = app.filter.to_lowercase();
    let apps = settings::section()
        .title(tr("Installed applications", "Aplikasi terpasang"))
        .add(field(
            tr("Search installed applications", "Cari aplikasi terpasang"),
            &app.filter,
            Message::Filter,
        ))
        .extend(
            state
                .entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| {
                    !entry.applet
                        && (entry.name.to_lowercase().contains(&filter)
                            || entry.id.to_lowercase().contains(&filter))
                })
                .take(24)
                .map(|(index, entry)| {
                    control(
                        &entry.name,
                        &entry.id,
                        tr("Select", "Pilih"),
                        Some(Message::ChooseApp(index)),
                    )
                }),
        );
    sections.push(apps).into()
}

fn panel<'a>(app: &'a Essentials, state: &'a Detected) -> Element<'a, Message> {
    let mut native_settings = settings::section()
        .title(tr("COSMIC panel and dock", "Panel dan dok COSMIC"))
        .add(native(
            state,
            tr(
                "Position, size, opacity & spacing",
                "Posisi, ukuran, opasitas & jarak",
            ),
            "panel",
        ))
        .add(native(
            state,
            tr("Dock layout & visibility", "Tata letak & visibilitas dok"),
            "dock",
        ))
        .add(native(
            state,
            tr("Tray & panel applets", "Baki & aplet panel"),
            "panel-applet",
        ))
        .add(native(
            state,
            tr(
                "Dock applets & Minimized Windows",
                "Aplet dok & Jendela Diminimalkan",
            ),
            "dock-applet",
        ));
    if state.platform.battery_percentage && !state.hardware.batteries.is_empty() {
        let enabled = state.show_battery_percentage;
        native_settings = native_settings.add(
            settings::item::builder(tr("Battery percentage", "Persentase baterai"))
                .description(native_status())
                .control(widget::toggler(enabled).on_toggle(Message::Battery)),
        );
    }
    let mut section = widget::Column::new().spacing(20).push(native_settings);
    if state.platform.settings_pages.contains("panel") {
        section = section.push(
            settings::section()
                .title(tr("Layout presets", "Prasetel tata letak"))
                .add(control(
                    tr("Classic desktop", "Desktop klasik"),
                    tr(
                        "Bottom panel. Dock hidden.",
                        "Panel bawah. Dok disembunyikan.",
                    ),
                    tr("Preview", "Pratinjau"),
                    Some(Message::Preset(Preset::Classic)),
                ))
                .add(control(
                    tr("Minimal desktop", "Desktop minimal"),
                    tr(
                        "Extra-small top panel. Dock hidden.",
                        "Panel atas ekstra kecil. Dok disembunyikan.",
                    ),
                    tr("Preview", "Pratinjau"),
                    Some(Message::Preset(Preset::Minimal)),
                ))
                .add(control(
                    tr("Modern COSMIC", "COSMIC modern"),
                    tr("Small top panel and dock.", "Panel atas kecil dan dok."),
                    tr("Preview", "Pratinjau"),
                    Some(Message::Preset(Preset::Modern)),
                )),
        );
    }
    let units = widget::Row::new()
        .spacing(6)
        .push(choice(
            tr("Bytes/s", "Bita/det"),
            app.network.unit == Unit::Bytes,
            Message::Unit(Unit::Bytes),
        ))
        .push(choice(
            "bit/s",
            app.network.unit == Unit::Bits,
            Message::Unit(Unit::Bits),
        ));
    let network_settings = settings::section()
        .title(tr("Network Speed", "Kecepatan Jaringan"))
        .add(applet_setting(
            state,
            NETWORK_SPEED,
            tr("Network Speed applet", "Aplet Kecepatan Jaringan"),
            tr(
                "Show upload and download speed on the panel.",
                "Tampilkan kecepatan unggah dan unduh di panel.",
            ),
            true,
        ))
        .add(field(
            tr(
                "Network interface (blank for automatic)",
                "Antarmuka jaringan (kosong untuk otomatis)",
            ),
            &app.network.interface,
            Message::Interface,
        ))
        .add(info(
            tr("Detected interfaces", "Antarmuka terdeteksi"),
            state.network_interfaces.join(", "),
        ))
        .add(field(
            tr(
                "Refresh interval in seconds",
                "Interval penyegaran dalam detik",
            ),
            &app.interval,
            Message::Interval,
        ))
        .add(settings::item::builder(tr("Units", "Satuan")).control(units))
        .add(
            widget::button::suggested(tr("Review network settings", "Tinjau pengaturan jaringan"))
                .on_press(Message::SaveNetwork),
        );
    widget::Column::new()
        .spacing(20)
        .push(network_settings)
        .push(section)
        .into()
}

fn appearance(state: &Detected) -> Element<'_, Message> {
    let night = if state.platform.settings_pages.contains("night-light") {
        native(state, tr("Night Light", "Cahaya Malam"), "night-light")
    } else if let Some(entry) = state
        .entries
        .iter()
        .find(|entry| entry.id == "io.github.cosmic_ext_nightlight.Settings")
    {
        control(
            tr("Night Light", "Cahaya Malam"),
            tr(
                "Installed community settings",
                "Pengaturan komunitas terpasang",
            ),
            tr("Open", "Buka"),
            Some(Message::DesktopEntry(entry.path.clone())),
        )
    } else {
        info(
            tr("Night Light", "Cahaya Malam"),
            tr(
                "No supported Night Light settings provider was found.",
                "Penyedia pengaturan Cahaya Malam yang didukung tidak ditemukan.",
            ),
        )
    };
    settings::section()
        .title(tr("Desktop appearance", "Tampilan desktop"))
        .add(native(
            state,
            tr("Theme, accent, icons & font", "Tema, aksen, ikon & fon"),
            "appearance",
        ))
        .add(native(
            state,
            tr("Motion preferences", "Preferensi gerakan"),
            "accessibility",
        ))
        .add(native(
            state,
            tr("Panel opacity", "Opasitas panel"),
            "panel",
        ))
        .add(night)
        .into()
}

fn hardware_page<'a>(app: &'a Essentials, state: &'a Detected) -> Element<'a, Message> {
    let mut backlight = settings::section().title(tr("Brightness", "Kecerahan"));
    for (index, light) in state.hardware.lights.iter().enumerate() {
        let low = if light.is_keyboard() { 0 } else { 1 };
        let title = if light.is_keyboard() {
            tr("Keyboard backlight", "Lampu latar keyboard")
        } else {
            tr("Screen brightness", "Kecerahan layar")
        };
        let live = state.platform.services.contains("org.freedesktop.login1");
        let slider = widget::slider(low..=100, app.lights[index].max(low), move |level| {
            Message::Brightness(index, level)
        });
        backlight = backlight
            .add(info(
                title,
                format!("{} · {}%", light.name, app.lights[index]),
            ))
            .add(settings::item::builder(tr("Set brightness", "Atur kecerahan")).control(slider))
            .add(control(
                tr("Use the selected level", "Gunakan tingkat yang dipilih"),
                "",
                tr("Apply", "Terapkan"),
                (live && !app.busy).then_some(Message::ApplyBrightness(index)),
            ));
    }
    if !state
        .hardware
        .lights
        .iter()
        .any(|light| light.is_keyboard())
    {
        backlight = backlight.add(info(
            tr("Keyboard backlight", "Lampu latar keyboard"),
            tr(
                "No standard kernel LED was detected.",
                "LED kernel standar tidak terdeteksi.",
            ),
        ));
    }
    let batteries = settings::section().title(tr("Battery", "Baterai")).extend(
        state.hardware.batteries.iter().map(|battery| {
            info(
                &battery.name,
                format!(
                    "{} · {} {} · {} {} · {} {}",
                    battery.status,
                    tr("Charge", "Daya"),
                    percent(battery.charge),
                    tr("Health", "Kesehatan"),
                    percent(battery.health),
                    tr("Charge limit", "Batas pengisian"),
                    percent(battery.limit)
                ),
            )
        }),
    );
    let sensors = settings::section()
        .title(tr("Sensors", "Sensor"))
        .add(info(
            tr("Ambient light sensor", "Sensor cahaya sekitar"),
            if state.hardware.ambient_light {
                tr("Detected", "Terdeteksi")
            } else {
                tr("Unavailable", "Tidak tersedia")
            },
        ))
        .extend(
            state
                .hardware
                .sensors
                .iter()
                .map(|(name, value)| info(name, value)),
        );
    let input = settings::section()
        .title(tr("Input", "Masukan"))
        .add(native(state, tr("Touchpad", "Papan sentuh"), "touchpad"))
        .add(native(
            state,
            tr("Keyboard shortcuts", "Pintasan keyboard"),
            "keyboard",
        ))
        .add(control(
            tr(
                "Refresh hardware readings",
                "Segarkan pembacaan perangkat keras",
            ),
            "",
            tr("Refresh", "Segarkan"),
            Some(Message::Refresh),
        ));
    widget::Column::new()
        .spacing(20)
        .push(backlight)
        .push(batteries)
        .push(sensors)
        .push(input)
        .into()
}

fn system<'a>(app: &'a Essentials, state: &'a Detected) -> Element<'a, Message> {
    let resources = settings::section()
        .title(tr("Resource snapshot", "Ringkasan sumber daya"))
        .add(info(
            tr("CPU load average", "Rata-rata beban CPU"),
            state.hardware.load.as_deref().unwrap_or("—"),
        ))
        .add(info(
            tr("Memory", "Memori"),
            state
                .hardware
                .memory
                .map(|(used, total)| {
                    format!(
                        "{:.1} / {:.1} GiB",
                        used as f64 / 1048576.0,
                        total as f64 / 1048576.0
                    )
                })
                .unwrap_or_default(),
        ))
        .extend(
            state
                .hardware
                .gpu
                .iter()
                .map(|(name, value)| info(name, format!("{value}%"))),
        )
        .extend(state.hardware.disks.iter().map(|(name, read, written)| {
            let gib = 1024.0 * 1024.0 * 1024.0;
            info(
                name,
                format!(
                    "{} {:.1} GiB · {} {:.1} GiB",
                    tr("Read since boot", "Baca sejak boot"),
                    *read as f64 / gib,
                    tr("Written since boot", "Tulis sejak boot"),
                    *written as f64 / gib
                ),
            )
        }))
        .add(control(
            tr("System Monitor applet", "Aplet Monitor Sistem"),
            "",
            tr("Open applets", "Buka aplet"),
            Some(Message::Page(Page::Applets)),
        ))
        .add(control(
            tr("Resource readings", "Pembacaan sumber daya"),
            "",
            tr("Refresh", "Segarkan"),
            Some(Message::Refresh),
        ));
    let settings = settings::section()
        .title(tr("System settings", "Pengaturan sistem"))
        .add(native(
            state,
            tr("Startup applications", "Aplikasi saat mulai"),
            "startup-apps",
        ))
        .add(native(
            state,
            tr("Default applications", "Aplikasi bawaan"),
            "default-apps",
        ))
        .add(auto_login(app, state))
        .add(info(
            tr("Clipboard history", "Riwayat papan klip"),
            tr(
                "Use an installed clipboard applet if available.",
                "Gunakan aplet papan klip yang terpasang jika tersedia.",
            ),
        ));
    widget::Column::new()
        .spacing(20)
        .push(resources)
        .push(settings)
        .into()
}

fn auto_login<'a>(app: &'a Essentials, state: &'a Detected) -> Element<'a, Message> {
    let title = tr("Automatic login", "Masuk otomatis");
    let Some(enabled) = state.auto_login else {
        return info(
            title,
            tr(
                "Requires the packaged authorization helper and stock COSMIC Greeter.",
                "Memerlukan helper otorisasi dari paket dan COSMIC Greeter standar.",
            ),
        );
    };
    let mut row = widget::Column::new().spacing(8).push(control(
        title,
        if enabled {
            tr(
                "Enabled · administrator permission required",
                "Aktif · perlu izin administrator",
            )
        } else {
            tr(
                "Disabled · administrator permission required",
                "Nonaktif · perlu izin administrator",
            )
        },
        if enabled {
            tr("Review disable", "Tinjau penonaktifan")
        } else {
            tr("Review enable", "Tinjau pengaktifan")
        },
        (!app.busy).then_some(Message::ReviewLogin(!enabled)),
    ));
    if let Some(enable) = app.confirm_login {
        row = row.push(widget::text::body(if enable {
            tr("Anyone with physical access can enter your account when the computer starts.",
                "Siapa pun yang memiliki akses fisik dapat masuk ke akun Anda saat komputer dinyalakan.")
        } else { tr("COSMIC Greeter will require sign-in at the next boot.", "COSMIC Greeter akan meminta masuk saat boot berikutnya.") }))
            .push(app.confirm_row(Message::ApplyLogin(enable), tr("Authenticate and apply", "Autentikasi dan terapkan")));
    }
    row.into()
}

fn applet_setting<'a>(
    state: &Detected,
    id: &'static str,
    name: &'static str,
    description: &'static str,
    supported: bool,
) -> Element<'a, Message> {
    let enabled = state.applet_enabled(id);
    let installed = state
        .entries
        .iter()
        .any(|entry| entry.applet && entry.id == id);
    if installed && (supported || enabled) && state.can_toggle_applet(id) {
        settings::item::builder(name)
            .description(description)
            .control(
                widget::toggler(enabled)
                    .on_toggle(move |enable| Message::Applet(id.into(), enable)),
            )
            .into()
    } else if installed && supported {
        native(state, name, "panel-applet")
    } else {
        info(
            name,
            tr("Unavailable in this session", "Tidak tersedia di sesi ini"),
        )
    }
}

fn applets<'a>(app: &'a Essentials, state: &'a Detected) -> Element<'a, Message> {
    let filter = app.filter.to_lowercase();
    let items = state
        .entries
        .iter()
        .filter(|entry| {
            entry.applet
                && (entry.name.to_lowercase().contains(&filter)
                    || entry.id.to_lowercase().contains(&filter))
        })
        .map(|entry| {
            let origin = if entry.id.starts_with("com.system76.") {
                tr("Native", "Bawaan")
            } else if entry.id.starts_with(essentials_core::APP_ID) {
                tr("Bundled", "Disertakan")
            } else {
                tr("External", "Eksternal")
            };
            let enabled = state.applet_enabled(&entry.id);
            let status = if enabled {
                tr("Enabled", "Aktif")
            } else {
                tr("Disabled", "Nonaktif")
            };
            let row = settings::item::builder(&entry.name)
                .description(format!("{origin} · {status}\n{}", entry.id))
                .icon(icon::from_name(entry.icon.as_str()).size(24).icon());
            let supported = if entry.id.ends_with(".ShowDesktop") {
                state.platform.show_desktop()
                    && !state
                        .entries
                        .iter()
                        .any(|item| item.id == "com.system76.CosmicAppletShowDesktop")
            } else {
                true
            };
            if matches!(
                entry.id.as_str(),
                SHOW_DESKTOP | NETWORK_SPEED | SYSTEM_MONITOR
            ) && (supported || enabled)
                && state.can_toggle_applet(&entry.id)
            {
                let id = entry.id.clone();
                row.control(
                    widget::toggler(enabled)
                        .on_toggle(move |enable| Message::Applet(id.clone(), enable)),
                )
                .into()
            } else {
                Element::from(row.control(widget::Space::new()))
            }
        });
    let known = settings::section()
        .title(tr("Community projects", "Proyek komunitas"))
        .add(control(
            "Minimon",
            "MPL-2.0",
            tr("Source", "Sumber"),
            Some(Message::Url(
                "https://github.com/cosmic-ext-orbit/cosmic-ext-applet-minimon",
            )),
        ))
        .add(control(
            "COSMIC Night Light",
            "MPL-2.0",
            tr("Source", "Sumber"),
            Some(Message::Url(
                "https://github.com/cosmic-nightlight/cosmic-ext-nightlight",
            )),
        ));
    widget::Column::new()
        .spacing(20)
        .push(
            settings::section()
                .title(tr("Installed applets", "Aplet terpasang"))
                .add(native(
                    state,
                    tr(
                        "Add, remove or arrange panel applets",
                        "Tambah, hapus atau atur aplet panel",
                    ),
                    "panel-applet",
                ))
                .add(native(
                    state,
                    tr(
                        "Add, remove or arrange dock applets",
                        "Tambah, hapus atau atur aplet dok",
                    ),
                    "dock-applet",
                ))
                .add(field(
                    tr("Search applets", "Cari aplet"),
                    &app.filter,
                    Message::Filter,
                ))
                .extend(items),
        )
        .push(known)
        .into()
}

fn backups(app: &Essentials) -> Element<'_, Message> {
    let backup = settings::section()
        .title(tr("Configuration files", "Berkas konfigurasi"))
        .add(info(
            tr("Backup scope", "Cakupan cadangan"),
            tr(
                "Essentials settings and selected COSMIC panel, applet and battery options.",
                "Pengaturan Essentials dan opsi panel, aplet, dan baterai COSMIC yang didukung.",
            ),
        ))
        .add(field(
            tr("Backup file path (.json)", "Jalur berkas cadangan (.json)"),
            &app.backup_path,
            Message::BackupPath,
        ))
        .add(
            widget::Row::new()
                .spacing(8)
                .push(widget::button::standard(tr("Export", "Ekspor")).on_press(Message::Export))
                .push(
                    widget::button::suggested(tr("Preview import", "Pratinjau impor"))
                        .on_press(Message::Import),
                ),
        )
        .add(control(
            tr("Restore defaults", "Pulihkan bawaan"),
            tr(
                "Remove overrides for managed settings.",
                "Hapus pengaturan khusus yang dikelola.",
            ),
            tr("Preview", "Pratinjau"),
            Some(Message::Defaults),
        ));
    let history = settings::section()
        .title(tr("Backup history", "Riwayat cadangan"))
        .extend(app.backups.iter().map(|path| {
            control(
                backup_date(path),
                "",
                tr("Preview restore", "Pratinjau pemulihan"),
                Some(Message::Restore(path.clone())),
            )
        }));
    widget::Column::new()
        .spacing(20)
        .push(backup)
        .push(history)
        .into()
}

fn backup_date(path: &std::path::Path) -> String {
    path.file_stem()
        .and_then(|name| name.to_str())
        .and_then(|name| name.parse().ok())
        .and_then(|stamp| jiff::Timestamp::from_nanosecond(stamp).ok())
        .map(|time| time.strftime("%Y-%m-%d %H:%M:%S UTC").to_string())
        .unwrap_or_else(|| {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
}

fn updates(app: &Essentials) -> Element<'_, Message> {
    let mut section = settings::section()
        .title(tr("Stable channel", "Kanal stabil"))
        .add(info(
            tr("Installed version", "Versi terpasang"),
            env!("CARGO_PKG_VERSION"),
        ))
        .add(info(
            tr("Available version", "Versi tersedia"),
            app.release
                .as_ref()
                .map(|release| release.tag_name.as_str())
                .unwrap_or("—"),
        ))
        .add(control(
            tr("GitHub Releases", "Rilis GitHub"),
            "",
            tr("Check now", "Periksa sekarang"),
            (!app.busy).then_some(Message::Check),
        ))
        .add(
            settings::item::builder(tr("Automatic checks", "Pemeriksaan otomatis"))
                .description(tr(
                    "Check on startup and daily while Essentials is open.",
                    "Periksa saat dibuka dan setiap hari selama Essentials terbuka.",
                ))
                .control(widget::toggler(app.auto_check).on_toggle(Message::AutoCheck)),
        );
    if let Some(enabled) = app
        .detected
        .as_ref()
        .and_then(|detected| detected.scheduled_checks)
    {
        section = section.add(control(
            tr(
                "Daily checks while Essentials is closed",
                "Pemeriksaan harian saat Essentials ditutup",
            ),
            if enabled {
                tr("Enabled", "Aktif")
            } else {
                tr("Disabled", "Nonaktif")
            },
            if enabled {
                tr("Disable schedule", "Nonaktifkan jadwal")
            } else {
                tr("Enable schedule", "Aktifkan jadwal")
            },
            (!app.busy).then_some(Message::ScheduleChecks(!enabled)),
        ));
    }
    if let Some(release) = &app.release {
        if let Some(notes) = &release.body {
            section = section.add(info(
                tr("Release notes", "Catatan rilis"),
                notes.chars().take(8000).collect::<String>(),
            ));
        }
        if release.is_newer() {
            section = section
                .add(field(
                    tr("Download directory", "Direktori unduhan"),
                    &app.download_path,
                    Message::DownloadPath,
                ))
                .add(control(
                    tr("Download package", "Unduh paket"),
                    tr(
                        "Verify SHA-256, then install the local package using APT.",
                        "Verifikasi SHA-256, lalu pasang paket lokal melalui APT.",
                    ),
                    tr("Download", "Unduh"),
                    (!app.busy).then_some(Message::Download),
                ));
        }
    }
    section.into()
}

fn about() -> Element<'static, Message> {
    let heading = widget::Row::new()
        .align_y(Alignment::Center)
        .spacing(16)
        .push(icon::icon(icon::from_svg_bytes(LOGO)).size(72))
        .push(
            widget::Column::new()
                .spacing(4)
                .push(widget::text::title2("COSMIC Essentials"))
                .push(widget::text(tr(
                    "Independent community project",
                    "Proyek komunitas independen",
                ))),
        );
    widget::Column::new()
        .spacing(20)
        .push(heading)
        .push(
            settings::section()
                .add(info(tr("Developer", "Pengembang"), "Endy Ardhie"))
                .add(info(tr("Version", "Versi"), env!("CARGO_PKG_VERSION")))
                .add(info(tr("License", "Lisensi"), "GPL-3.0-or-later"))
                .add(control(
                    tr("Project repository", "Repositori proyek"),
                    "",
                    tr("Open", "Buka"),
                    Some(Message::Url(REPOSITORY)),
                )),
        )
        .into()
}

fn percent(value: Option<u64>) -> String {
    value
        .map(|value| format!("{value}%"))
        .unwrap_or_else(|| "—".into())
}

fn settings_message(state: &Detected, page: &'static str) -> Option<Message> {
    state
        .platform
        .settings_pages
        .contains(page)
        .then_some(Message::Settings(page))
}

fn native(state: &Detected, label: &'static str, page: &'static str) -> Element<'static, Message> {
    if let Some(message) = settings_message(state, page) {
        control(
            label,
            native_status(),
            tr("COSMIC Settings", "Pengaturan COSMIC"),
            Some(message),
        )
    } else {
        info(
            label,
            tr(
                "COSMIC settings page unavailable",
                "Halaman pengaturan COSMIC tidak tersedia",
            ),
        )
    }
}

fn native_status() -> &'static str {
    tr("Native feature available", "Fitur bawaan tersedia")
}

fn field<'a>(
    label: &'static str,
    value: &'a str,
    update: fn(String) -> Message,
) -> Element<'a, Message> {
    widget::Column::new()
        .width(Length::Fill)
        .spacing(4)
        .push(widget::text::body(label))
        .push(widget::text_input(label, value).on_input(update))
        .into()
}

fn choice(
    label: impl Into<Cow<'static, str>>,
    selected: bool,
    message: Message,
) -> Element<'static, Message> {
    let label = label.into();
    let button = if selected {
        widget::button::suggested(label)
    } else {
        widget::button::standard(label)
    };
    button.on_press(message).into()
}

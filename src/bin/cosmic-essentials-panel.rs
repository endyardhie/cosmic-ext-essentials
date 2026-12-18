// SPDX-License-Identifier: GPL-3.0-or-later

use cosmic::{
    Core,
    iced::{Font, Subscription, advanced::text::Wrapping, window},
    prelude::*,
    widget,
};
use essentials_core::{
    backup::NetworkSettings,
    hardware,
    network::{self, Sample},
    show_desktop,
};
use std::{process::Command, time::Duration};

const DESKTOP: u8 = 0;
const NETWORK: u8 = 1;
const SYSTEM: u8 = 2;

fn main() -> cosmic::iced::Result {
    match std::env::args().nth(1).as_deref() {
        Some("show-desktop") => cosmic::applet::run::<Panel<DESKTOP>>(()),
        Some("network") => cosmic::applet::run::<Panel<NETWORK>>(()),
        Some("system") => cosmic::applet::run::<Panel<SYSTEM>>(()),
        _ => {
            eprintln!("Usage: cosmic-essentials-panel [show-desktop | network | system]");
            std::process::exit(2);
        }
    }
}

#[derive(Clone, Debug)]
enum Message {
    Tick,
    Open,
    Close(window::Id),
    ShowDesktop,
    DesktopResult(Result<show_desktop::Outcome, String>),
    Settings,
}

struct Panel<const MODE: u8> {
    core: Core,
    popup: Option<window::Id>,
    config: NetworkSettings,
    previous: Option<Sample>,
    cpu: Option<hardware::CpuSample>,
    label: String,
    detail: String,
    error: Option<String>,
    busy: bool,
}

impl<const MODE: u8> cosmic::Application for Panel<MODE> {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = match MODE {
        DESKTOP => "io.github.endyardhie.CosmicEssentials.ShowDesktop",
        NETWORK => "io.github.endyardhie.CosmicEssentials.NetworkSpeed",
        _ => "io.github.endyardhie.CosmicEssentials.SystemMonitor",
    };

    fn core(&self) -> &Core {
        &self.core
    }
    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }
    fn init(core: Core, (): ()) -> (Self, Task<cosmic::Action<Message>>) {
        let mut panel = Self {
            core,
            popup: None,
            config: NetworkSettings::load(),
            previous: None,
            cpu: None,
            label: String::new(),
            detail: String::new(),
            error: None,
            busy: false,
        };
        panel.tick();
        (panel, Task::none())
    }

    fn subscription(&self) -> Subscription<Message> {
        let seconds = match MODE {
            NETWORK => self.config.seconds,
            SYSTEM => 2,
            _ => return Subscription::none(),
        };
        cosmic::iced::time::every(Duration::from_secs(seconds)).map(|_| Message::Tick)
    }

    fn view(&self) -> Element<'_, Message> {
        if MODE == DESKTOP {
            let button = self.core.applet.icon_button("user-desktop-symbolic");
            return if self.busy {
                button.into()
            } else {
                button.on_press(Message::ShowDesktop).into()
            };
        }
        if MODE == NETWORK {
            let applet = &self.core.applet;
            let (padding, _) = applet.suggested_padding(true);
            let label_width = 116.0;
            let button_width = label_width + f32::from(padding) * 2.0;
            let fits = applet
                .suggested_bounds
                .is_none_or(|bounds| bounds.width <= 0.0 || bounds.width >= button_width);
            let name = tr("Network Speed", "Kecepatan Jaringan");
            let content = if applet.is_horizontal() && fits {
                applet
                    .text_button(
                        widget::text::caption(&self.label)
                            .font(Font::MONOSPACE)
                            .size(11)
                            .width(label_width)
                            .wrapping(Wrapping::None),
                        Message::Open,
                    )
                    .width(button_width)
                    .name(name)
                    .description(self.detail.clone())
            } else {
                applet
                    .icon_button("network-transmit-receive-symbolic")
                    .name(name)
                    .description(self.detail.clone())
                    .on_press(Message::Open)
            };
            return applet.autosize_window(content).into();
        }
        if self.core.applet.is_horizontal() {
            self.core
                .applet
                .text_button(widget::text::caption(&self.label), Message::Open)
                .into()
        } else {
            self.core
                .applet
                .icon_button("utilities-system-monitor-symbolic")
                .on_press(Message::Open)
                .into()
        }
    }

    fn view_window(&self, _: window::Id) -> Element<'_, Message> {
        let title = match MODE {
            DESKTOP => tr("Show Desktop", "Tampilkan desktop"),
            NETWORK => tr("Network Speed", "Kecepatan Jaringan"),
            _ => tr("System Monitor", "Monitor Sistem"),
        };
        self.core
            .applet
            .popup_container(
                widget::Column::new()
                    .spacing(10)
                    .padding(12)
                    .push(widget::text::heading(title))
                    .push(widget::text(self.error.as_deref().unwrap_or(&self.detail)))
                    .push(
                        widget::button::standard("COSMIC Essentials").on_press(Message::Settings),
                    ),
            )
            .into()
    }

    fn on_close_requested(&self, id: window::Id) -> Option<Message> {
        Some(Message::Close(id))
    }

    fn update(&mut self, message: Message) -> Task<cosmic::Action<Message>> {
        use cosmic::iced::platform_specific::shell::wayland::commands::popup::{
            destroy_popup, get_popup,
        };
        match message {
            Message::Tick => self.tick(),
            Message::Open => {
                if let Some(id) = self.popup.take() {
                    return destroy_popup(id);
                }
                if let Some(parent) = self.core.main_window_id() {
                    let id = window::Id::unique();
                    self.popup = Some(id);
                    return get_popup(
                        self.core
                            .applet
                            .get_popup_settings(parent, id, None, None, None),
                    );
                }
            }
            Message::Close(id) => {
                if self.popup == Some(id) {
                    self.popup = None;
                }
            }
            Message::ShowDesktop => {
                self.busy = true;
                return cosmic::task::future(async {
                    Message::DesktopResult(
                        tokio::task::spawn_blocking(|| {
                            show_desktop::toggle().map_err(|err| err.to_string())
                        })
                        .await
                        .unwrap_or_else(|err| Err(err.to_string())),
                    )
                });
            }
            Message::DesktopResult(result) => {
                self.busy = false;
                self.error = result.err();
                if self.error.is_some()
                    && self.popup.is_none()
                    && let Some(parent) = self.core.main_window_id()
                {
                    let id = window::Id::unique();
                    self.popup = Some(id);
                    return get_popup(
                        self.core
                            .applet
                            .get_popup_settings(parent, id, None, None, None),
                    );
                }
            }
            Message::Settings => {
                if let Err(err) = Command::new("cosmic-ext-essentials").spawn() {
                    self.error = Some(err.to_string());
                }
            }
        }
        Task::none()
    }
}

impl<const MODE: u8> Panel<MODE> {
    fn tick(&mut self) {
        match MODE {
            NETWORK => {
                // Read the tiny config only while this applet is running.
                let config = NetworkSettings::load();
                let new = Sample::capture(&config.interface);
                let rates = new
                    .as_ref()
                    .zip(self.previous.as_ref())
                    .and_then(|(sample, previous)| sample.rate_since(previous));
                let (down, up) = rates.map_or_else(
                    || ("—".to_owned(), "—".to_owned()),
                    |(down, up)| {
                        (
                            network::compact_rate(down, config.unit),
                            network::compact_rate(up, config.unit),
                        )
                    },
                );
                self.label = format!("↓{down:>7} ↑{up:>7}");
                self.detail = if let Some(sample) = &new {
                    let (down, up) = rates.map_or_else(
                        || ("—".to_owned(), "—".to_owned()),
                        |(down, up)| {
                            (
                                network::format_rate(down, config.unit),
                                network::format_rate(up, config.unit),
                            )
                        },
                    );
                    format!(
                        "{}\n{}  {down}\n{}  {up}",
                        sample.interface(),
                        tr("Download", "Unduh"),
                        tr("Upload", "Unggah")
                    )
                } else {
                    tr(
                        "No usable network interface",
                        "Tidak ada antarmuka jaringan yang dapat digunakan",
                    )
                    .into()
                };
                self.config = config;
                self.previous = new;
            }
            SYSTEM => {
                let load = hardware::load_average().unwrap_or_else(|| "—".into());
                self.label = hardware::memory()
                    .map(|(used, total)| format!("RAM {:.0}%", used as f64 / total as f64 * 100.0))
                    .unwrap_or_else(|| "RAM —".into());
                let sample = hardware::CpuSample::capture();
                let busy = sample
                    .zip(self.cpu)
                    .and_then(|(now, previous)| now.busy_since(previous));
                self.cpu = sample;
                if let Some(busy) = busy {
                    self.label = format!("CPU {busy:.0}% · {}", self.label);
                }
                self.detail = format!(
                    "{}\n{} {load}",
                    self.label,
                    tr("CPU load average", "Rata-rata beban CPU")
                );
            }
            _ => {}
        }
    }
}

fn tr(en: &'static str, id: &'static str) -> &'static str {
    let locale = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|key| std::env::var(key).ok())
        .find(|value| !value.is_empty());
    if locale.is_some_and(|value| value.split([':', '.', '_', '-']).next() == Some("id")) {
        id
    } else {
        en
    }
}

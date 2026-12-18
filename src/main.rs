// SPDX-License-Identifier: GPL-3.0-or-later

mod app;
mod pages;

use cosmic::app::Settings;
use essentials_core::{desktop, show_desktop, updates};

fn main() -> std::process::ExitCode {
    if rustix::process::geteuid().is_root() {
        eprintln!("COSMIC Essentials runs as a regular desktop user.");
        return std::process::ExitCode::FAILURE;
    }
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [] => open(app::Page::Overview),
        [flag, page] if flag == "--page" => app::Page::from_arg(page)
            .ok_or_else(|| "Unknown settings page".into()).and_then(open),
        [flag] if flag == "--show-desktop" => {
            show_desktop::toggle().map(|outcome| println!("{outcome:?}"))
        }
        [flag, kind, value] if flag == "--open-shortcut" => desktop::open_shortcut(kind, value),
        [flag] if flag == "--check-updates" => check_updates(),
        [flag] if flag == "--version" => {
            println!("COSMIC Essentials {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => Err(
            "Usage: cosmic-ext-essentials [--page PAGE | --show-desktop | --check-updates | --version]".into(),
        ),
    };
    match result {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("COSMIC Essentials: {err}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn check_updates() -> essentials_core::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let release = runtime.block_on(updates::check())?;
    updates::save_cache(release.as_ref())?;
    match release {
        Some(release) => println!("Stable release {}", release.version()?),
        None => println!("No stable release is published."),
    }
    Ok(())
}

fn open(page: app::Page) -> essentials_core::Result<()> {
    cosmic::app::run::<app::Essentials>(
        Settings::default()
            .size(cosmic::iced::Size::new(1040.0, 720.0))
            .size_limits(
                cosmic::iced::Limits::NONE
                    .min_width(440.0)
                    .min_height(380.0),
            ),
        page,
    )
    .map_err(|err| err.to_string().into())
}

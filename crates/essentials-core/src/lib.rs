// SPDX-License-Identifier: GPL-3.0-or-later

pub mod backup;
pub mod desktop;
pub mod hardware;
pub mod network;
pub mod platform;
pub mod show_desktop;
pub mod updates;

pub const APP_ID: &str = "io.github.endyardhie.CosmicEssentials";
pub const REPOSITORY: &str = "https://github.com/endyardhie/cosmic-ext-essentials";

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

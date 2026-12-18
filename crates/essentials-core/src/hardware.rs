// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct Backlight {
    subsystem: &'static str,
    pub name: String,
    pub level: u32,
    pub max: u32,
}

impl Backlight {
    pub fn percentage(&self) -> u32 {
        (u64::from(self.level) * 100 / u64::from(self.max)) as u32
    }

    pub async fn set_percentage(&self, percent: u32) -> crate::Result<()> {
        if percent > 100 || (self.subsystem == "backlight" && percent == 0) {
            return Err("Brightness is outside the supported range".into());
        }
        let level = (u64::from(self.max) * u64::from(percent)).div_ceil(100) as u32;
        let connection = zbus::Connection::system().await?;
        let session = zbus::Proxy::new(
            &connection,
            "org.freedesktop.login1",
            "/org/freedesktop/login1/session/auto",
            "org.freedesktop.login1.Session",
        )
        .await?;
        session
            .call::<_, _, ()>("SetBrightness", &(self.subsystem, &self.name, level))
            .await?;
        Ok(())
    }

    pub fn is_keyboard(&self) -> bool {
        self.subsystem == "leds"
    }
}

#[derive(Clone, Debug, Default)]
pub struct Hardware {
    pub lights: Vec<Backlight>,
    pub batteries: Vec<Battery>,
    pub sensors: Vec<(String, String)>,
    pub ambient_light: bool,
    pub load: Option<String>,
    pub memory: Option<(u64, u64)>,
    pub disks: Vec<(String, u64, u64)>,
    pub gpu: Vec<(String, u64)>,
}

#[derive(Clone, Debug)]
pub struct Battery {
    pub name: String,
    pub status: String,
    pub charge: Option<u64>,
    pub health: Option<u64>,
    pub limit: Option<u64>,
}

impl Hardware {
    pub fn detect() -> Self {
        let lights = ["backlight", "leds"]
            .into_iter()
            .flat_map(|subsystem| {
                children(Path::new(&format!("/sys/class/{subsystem}"))).filter_map(move |path| {
                    let name = path.file_name()?.to_str()?.to_owned();
                    if subsystem == "leds" && !name.ends_with(":kbd_backlight") {
                        return None;
                    }
                    let max = number(path.join("max_brightness"))?;
                    let level = number(path.join("brightness"))?;
                    (max > 0 && level <= max).then_some(Backlight {
                        subsystem,
                        name,
                        level,
                        max,
                    })
                })
            })
            .collect();
        let batteries = children(Path::new("/sys/class/power_supply"))
            .filter_map(|path| {
                if read(path.join("type"))? != "Battery"
                    || read(path.join("scope")).as_deref() == Some("Device")
                {
                    return None;
                }
                let health = ["energy", "charge"].into_iter().find_map(|kind| {
                    let full = number::<u64>(path.join(format!("{kind}_full")))?;
                    let design = number::<u64>(path.join(format!("{kind}_full_design")))?;
                    full.checked_mul(100)?.checked_div(design)
                });
                Some(Battery {
                    name: path.file_name()?.to_str()?.to_owned(),
                    status: read(path.join("status")).unwrap_or_default(),
                    charge: number(path.join("capacity")),
                    health,
                    limit: number(path.join("charge_control_end_threshold")),
                })
            })
            .collect();
        let sensors = children(Path::new("/sys/class/hwmon"))
            .flat_map(|path| {
                let device = read(path.join("name")).unwrap_or_default();
                children(&path).filter_map(move |input| {
                    let key = input.file_name()?.to_str()?.strip_suffix("_input")?;
                    let value = number::<i64>(&input)?;
                    let display = if key.starts_with("temp") {
                        format!("{:.1} °C", value as f64 / 1000.0)
                    } else if key.starts_with("fan") {
                        format!("{value} RPM")
                    } else {
                        return None;
                    };
                    let label =
                        read(path.join(format!("{key}_label"))).unwrap_or_else(|| key.to_owned());
                    Some((format!("{device} · {label}"), display))
                })
            })
            .collect();
        let ambient_light = children(Path::new("/sys/bus/iio/devices")).any(|path| {
            path.join("in_illuminance_raw").exists() || path.join("in_illuminance_input").exists()
        });
        Self {
            lights,
            batteries,
            sensors,
            ambient_light,
            load: load_average(),
            memory: memory(),
            disks: disk_totals(),
            gpu: gpu_utilization(),
        }
    }
}

pub fn memory() -> Option<(u64, u64)> {
    let data = fs::read_to_string("/proc/meminfo").ok()?;
    let get = |key: &str| -> Option<u64> {
        data.lines()
            .find_map(|line| line.strip_prefix(key))?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    };
    let total = get("MemTotal:")?;
    Some((total.saturating_sub(get("MemAvailable:")?), total))
}

pub fn load_average() -> Option<String> {
    let data = fs::read_to_string("/proc/loadavg").ok()?;
    Some(
        data.split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" / "),
    )
}

fn children(path: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    fs::read_dir(path)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
}

fn number<T: std::str::FromStr>(path: impl AsRef<Path>) -> Option<T> {
    read(path)?.parse().ok()
}

fn read(path: impl AsRef<Path>) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_owned())
}

#[derive(Clone, Copy, Debug)]
pub struct CpuSample {
    total: u64,
    idle: u64,
}

impl CpuSample {
    pub fn capture() -> Option<Self> {
        let stat = fs::read_to_string("/proc/stat").ok()?;
        let line = stat.lines().next()?.strip_prefix("cpu ")?;
        let counters = line
            .split_whitespace()
            .take(8)
            .map(str::parse::<u64>)
            .collect::<std::result::Result<Vec<_>, _>>()
            .ok()?;
        let idle = counters.get(3)? + counters.get(4).unwrap_or(&0);
        Some(Self {
            total: counters.iter().sum(),
            idle,
        })
    }

    pub fn busy_since(self, previous: Self) -> Option<f64> {
        let total = self.total.checked_sub(previous.total)?;
        let idle = self.idle.checked_sub(previous.idle)?;
        let busy = total.checked_sub(idle)?;
        (total > 0).then(|| busy as f64 * 100.0 / total as f64)
    }
}

pub fn disk_totals() -> Vec<(String, u64, u64)> {
    children(Path::new("/sys/block"))
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?;
            if name.starts_with("loop")
                || name.starts_with("ram")
                || name.starts_with("zram")
                || read(path.join("queue/rotational"))? != "0"
                || !path.join("device").exists()
            {
                return None;
            }
            let contents = read(path.join("stat"))?;
            let mut columns = contents.split_whitespace();
            let read_sectors: u64 = columns.nth(2)?.parse().ok()?;
            let written_sectors: u64 = columns.nth(3)?.parse().ok()?;
            Some((
                name.to_owned(),
                read_sectors.saturating_mul(512),
                written_sectors.saturating_mul(512),
            ))
        })
        .collect()
}

pub fn gpu_utilization() -> Vec<(String, u64)> {
    children(Path::new("/sys/class/drm"))
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.strip_prefix("card")?;
            if !name.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let percent = number::<u64>(path.join("device/gpu_busy_percent"))?;
            Some((format!("GPU {name}"), percent))
        })
        .collect()
}

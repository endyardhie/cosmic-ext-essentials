// SPDX-License-Identifier: GPL-3.0-or-later

use std::{collections::BTreeMap, fs, time::Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Unit {
    #[default]
    Bytes,
    Bits,
}

#[derive(Clone, Debug)]
pub struct Sample {
    interface: String,
    time: Instant,
    received: u64,
    sent: u64,
}

impl Sample {
    pub fn capture(preferred: &str) -> Option<Self> {
        let counters = interfaces();
        let default = default_interface();
        let (interface, &(received, sent)) = if preferred.is_empty() {
            default
                .as_ref()
                .and_then(|name| counters.get_key_value(name))
                .or_else(|| counters.iter().next())?
        } else {
            counters.get_key_value(preferred)?
        };
        Some(Self {
            interface: interface.to_owned(),
            time: Instant::now(),
            received,
            sent,
        })
    }

    pub fn interface(&self) -> &str {
        &self.interface
    }

    pub fn rate_since(&self, previous: &Self) -> Option<(f64, f64)> {
        let seconds = self
            .time
            .checked_duration_since(previous.time)?
            .as_secs_f64();
        if self.interface != previous.interface || seconds == 0.0 {
            return None;
        }
        Some((
            self.received.checked_sub(previous.received)? as f64 / seconds,
            self.sent.checked_sub(previous.sent)? as f64 / seconds,
        ))
    }
}

pub fn interfaces() -> BTreeMap<String, (u64, u64)> {
    fs::read_to_string("/proc/net/dev")
        .map(|data| parse(&data))
        .unwrap_or_default()
}

fn parse(data: &str) -> BTreeMap<String, (u64, u64)> {
    data.lines()
        .filter_map(|line| {
            let (name, columns) = line.rsplit_once(':')?;
            let name = name.trim();
            if name == "lo" || name.is_empty() {
                return None;
            }
            let mut fields = columns.split_whitespace();
            Some((
                name.to_owned(),
                (fields.next()?.parse().ok()?, fields.nth(7)?.parse().ok()?),
            ))
        })
        .collect()
}

fn default_interface() -> Option<String> {
    let ipv4 = fs::read_to_string("/proc/net/route").unwrap_or_default();
    if let Some((_, interface)) = ipv4
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.get(1)? != &"00000000"
                || fields.get(7)? != &"00000000"
                || u32::from_str_radix(fields.get(3)?, 16).ok()? & 1 == 0
            {
                return None;
            }
            Some((
                fields.get(6)?.parse::<u64>().ok()?,
                fields.first()?.to_string(),
            ))
        })
        .min()
    {
        return Some(interface);
    }
    let ipv6 = fs::read_to_string("/proc/net/ipv6_route").ok()?;
    ipv6.lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.first()? != &"00000000000000000000000000000000"
                || fields.get(1)? != &"00"
                || fields.last()? == &"lo"
                || u32::from_str_radix(fields.get(8)?, 16).ok()? & 1 == 0
            {
                return None;
            }
            Some((
                u64::from_str_radix(fields.get(5)?, 16).ok()?,
                fields.last()?.to_string(),
            ))
        })
        .min()
        .map(|(_, interface)| interface)
}

pub fn format_rate(bytes: f64, unit: Unit) -> String {
    let (mut rate, base, units) = match unit {
        Unit::Bytes => (bytes, 1024.0, ["B/s", "KiB/s", "MiB/s", "GiB/s"]),
        Unit::Bits => (bytes * 8.0, 1000.0, ["bit/s", "kbit/s", "Mbit/s", "Gbit/s"]),
    };
    for name in &units[..3] {
        if rate < base {
            return format!("{rate:.1} {name}");
        }
        rate /= base;
    }
    format!("{rate:.1} {}", units[3])
}

/// Short, bounded labels for the panel. The popup retains the full units.
pub fn compact_rate(bytes: f64, unit: Unit) -> String {
    let (mut rate, base, units) = match unit {
        Unit::Bytes => (
            bytes,
            1024.0,
            ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"],
        ),
        Unit::Bits => (
            bytes * 8.0,
            1000.0,
            ["b", "kb", "Mb", "Gb", "Tb", "Pb", "Eb"],
        ),
    };
    if !rate.is_finite() || rate < 0.0 {
        return "—".into();
    }
    for (level, name) in units.into_iter().enumerate() {
        if rate.round() < base {
            return if level > 0 && rate < 9.95 {
                format!("{rate:.1}{name}")
            } else {
                format!("{rate:.0}{name}")
            };
        }
        rate /= base;
    }
    "—".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_ignore_loopback_and_use_transmit_bytes() {
        assert_eq!(
            parse("lo: 13\nwlan1: 23 0 0 0 0 0 0 0 59 0"),
            BTreeMap::from([("wlan1".into(), (23, 59))])
        );
        assert_eq!(format_rate(125.0, Unit::Bits), "1.0 kbit/s");
        assert_eq!(format_rate(1024.0, Unit::Bytes), "1.0 KiB/s");
    }

    #[test]
    fn panel_rates_fit_the_same_space_across_units() {
        assert_eq!(compact_rate(0.0, Unit::Bytes), "0B");
        assert_eq!(compact_rate(1023.75, Unit::Bytes), "1.0KiB");
        assert_eq!(compact_rate(125.0, Unit::Bits), "1.0kb");
        assert_eq!(compact_rate(1024.0 * 1023.0, Unit::Bytes), "1023KiB");
        assert_eq!(compact_rate(f64::INFINITY, Unit::Bits), "—");
    }

    #[test]
    fn counter_reset_is_not_a_spike() {
        let first = Sample {
            interface: "wifi".into(),
            time: Instant::now(),
            received: 12,
            sent: 12,
        };
        let mut next = first.clone();
        next.time += std::time::Duration::from_secs(1);
        next.sent = 2;
        assert_eq!(next.rate_since(&first), None);
    }
}

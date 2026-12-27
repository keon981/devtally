use std::{path::Path, time::Instant};

use anyhow::{Context, Result};
use sysinfo::{Components, CpuRefreshKind, Disks, MemoryRefreshKind, Networks, RefreshKind, System};

#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    /// 0–100, averaged over all cores.
    pub cpu: f32,
    pub cores: Vec<f32>,
    /// Hottest CPU sensor in °C, when the machine exposes one.
    pub cpu_temperature: Option<f32>,
    pub memory_used: u64,
    pub memory_total: u64,
    pub swap_used: u64,
    pub disk_free: u64,
    pub disk_total: u64,
    /// Bytes per second.
    pub download: f64,
    pub upload: f64,
    /// Bytes since the computer started.
    pub downloaded: u64,
    pub uploaded: u64,
    pub battery: Option<Battery>,
    pub uptime_seconds: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Battery {
    /// All percentages are 0–100.
    pub charge: f32,
    pub health: f32,
    pub cycles: Option<u32>,
    pub charging: bool,
    pub on_battery: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Machine {
    pub os: String,
    pub cpu: String,
    pub cores: usize,
}

/// Keeps what rates need between samples.
pub struct Monitor {
    system: System,
    networks: Option<Networks>,
    components: Option<Components>,
    disks: Option<Disks>,
    battery: Option<(battery::Manager, battery::Battery)>,
    last_sample: Instant,
}

impl Monitor {
    pub fn new() -> Result<Self> {
        let battery = battery::Manager::new().ok().and_then(|manager| {
            let first = manager.batteries().ok()?.next()?.ok()?;
            Some((manager, first))
        });
        Ok(Self {
            system: System::new_with_specifics(
                RefreshKind::nothing()
                    .with_cpu(CpuRefreshKind::nothing().with_usage())
                    .with_memory(MemoryRefreshKind::everything()),
            )
            .context("無法讀取系統資訊")?,
            networks: Networks::new_with_refreshed_list().ok(),
            components: Components::new_with_refreshed_list().ok(),
            disks: Disks::new_with_refreshed_list().ok(),
            battery,
            last_sample: Instant::now(),
        })
    }

    pub fn machine(&self) -> Machine {
        let cpus = self.system.cpus();
        Machine {
            os: System::long_os_version().unwrap_or_default(),
            cpu: cpus.first().map(|c| c.brand().trim().to_owned()).unwrap_or_default(),
            cores: cpus.len(),
        }
    }

    /// CPU and network figures cover the time since the previous call, so call this at least
    /// `sysinfo::MINIMUM_CPU_UPDATE_INTERVAL` apart.
    pub fn sample(&mut self) -> Snapshot {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        let elapsed = self.last_sample.elapsed().as_secs_f64().max(0.001);
        self.last_sample = Instant::now();

        let (mut received, mut sent, mut downloaded, mut uploaded) = (0, 0, 0, 0);
        if let Some(networks) = &mut self.networks {
            networks.refresh(true);
            for (_, data) in networks.iter().filter(|(name, _)| is_physical(&name.to_string_lossy())) {
                received += data.received();
                sent += data.transmitted();
                downloaded += data.total_received();
                uploaded += data.total_transmitted();
            }
        }
        let cpu_temperature = self.components.as_mut().and_then(|components| {
            components.refresh(false);
            components
                .iter()
                .filter(|c| is_cpu_sensor(c.label()))
                .filter_map(|c| c.temperature())
                // Unplugged or sleeping sensors report 0 or nonsense.
                .filter(|t| (1.0..130.0).contains(t))
                .reduce(f32::max)
        });
        // Only the system disk: asking macOS about every mounted volume is slow and logs errors.
        let (disk_free, disk_total) = self
            .disks
            .as_mut()
            .and_then(|disks| disks.list_mut().iter_mut().find(|d| d.mount_point() == Path::new("/")))
            .map_or((0, 0), |disk| {
                disk.refresh();
                (disk.available_space(), disk.total_space())
            });

        Snapshot {
            cpu: self.system.global_cpu_usage(),
            cores: self.system.cpus().iter().map(|c| c.usage()).collect(),
            cpu_temperature,
            memory_used: self.system.used_memory(),
            memory_total: self.system.total_memory(),
            swap_used: self.system.used_swap(),
            disk_free,
            disk_total,
            download: received as f64 / elapsed,
            upload: sent as f64 / elapsed,
            downloaded,
            uploaded,
            battery: self.read_battery(),
            uptime_seconds: System::uptime().ok(),
        }
    }

    fn read_battery(&mut self) -> Option<Battery> {
        let (manager, battery) = self.battery.as_mut()?;
        manager.refresh(battery).ok()?;
        let percent = |ratio: battery::units::Ratio| {
            ratio.get::<battery::units::ratio::percent>().clamp(0.0, 100.0)
        };
        Some(Battery {
            charge: percent(battery.state_of_charge()),
            health: percent(battery.state_of_health()),
            cycles: battery.cycle_count(),
            charging: battery.state() == battery::State::Charging,
            on_battery: battery.state() == battery::State::Discharging,
        })
    }
}

/// Wi-Fi and Ethernet only. VPN tunnels and bridges carry the same bytes a second time.
pub(crate) fn is_physical(interface: &str) -> bool {
    let prefixes: &[&str] = if cfg!(target_os = "macos") { &["en"] } else { &["en", "eth", "wl"] };
    prefixes.iter().any(|p| interface.starts_with(p))
}

/// "PMU tdie…" on Apple silicon; the other names are Intel Macs and Linux.
fn is_cpu_sensor(label: &str) -> bool {
    ["tdie", "CPU", "Core ", "Package id"].iter().any(|part| label.contains(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_real_interfaces_and_cpu_sensors() {
        assert!(is_physical("en0"));
        assert!(!is_physical("lo0") && !is_physical("utun4") && !is_physical("bridge0"));
        assert!(is_cpu_sensor("PMU tdie7") && is_cpu_sensor("Package id 0"));
        assert!(!is_cpu_sensor("gas gauge battery") && !is_cpu_sensor("NAND CH0 temp"));
    }
}

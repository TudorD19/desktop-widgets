//! Battery level (Battery widget) and CPU / memory / disk / network use (System widget).

use serde_json::{json, Value};
use std::time::Instant;
use sysinfo::{CpuRefreshKind, DiskRefreshKind, Disks, MemoryRefreshKind, Networks, RefreshKind, System};

/// Battery info straight from Windows.
pub fn battery() -> Value {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        // SAFETY: GetSystemPowerStatus only fills in the struct we pass.
        let mut st: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        if unsafe { GetSystemPowerStatus(&mut st) } == 0 {
            return json!({ "hasBattery": false });
        }
        return battery_from_status(st.ACLineStatus, st.BatteryFlag, st.BatteryLifePercent, st.BatteryLifeTime);
    }
    #[cfg(not(windows))]
    {
        json!({ "hasBattery": false })
    }
}

/// Turns Windows' raw numbers into what the widget needs.
/// `ac`: 1 = plugged in. `flag`: 8 = charging, 128 = no battery, 255 = unknown.
/// `percent`: 0-100 or 255 (unknown). `seconds_left`: u32::MAX when unknown.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn battery_from_status(ac: u8, flag: u8, percent: u8, seconds_left: u32) -> Value {
    // 128 = "no system battery" (255 means "unknown right now", which also has that bit set).
    let no_battery = flag != 255 && flag & 128 != 0;
    if no_battery || percent > 100 {
        return json!({ "hasBattery": false });
    }
    let plugged_in = ac == 1;
    let charging = if flag == 255 { plugged_in && percent < 100 } else { flag & 8 != 0 };
    json!({
        "hasBattery": true,
        "level": f64::from(percent) / 100.0,
        "pluggedIn": plugged_in,
        "charging": charging,
        // Windows only knows the time left while running on battery.
        "dischargingTime": if !plugged_in && seconds_left != u32::MAX { Some(seconds_left) } else { None },
    })
}

/// Keeps the CPU/network counters between checks (usage is measured as a difference).
pub struct Sampler {
    sys: System,
    disks: Disks,
    nets: Networks,
    last: Instant,
}

impl Sampler {
    pub fn new() -> Self {
        let sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        );
        Self { sys, disks: Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_storage()), nets: Networks::new_with_refreshed_list(), last: Instant::now() }
    }

    pub fn sample(&mut self) -> Value {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        self.disks.refresh_specifics(true, DiskRefreshKind::nothing().with_storage());
        self.nets.refresh(true);
        let secs = self.last.elapsed().as_secs_f64().max(0.001);
        self.last = Instant::now();

        let (down, up) = self
            .nets
            .iter()
            .filter(|(name, _)| !is_virtual_adapter(name))
            .fold((0u64, 0u64), |(d, u), (_, n)| (d + n.received(), u + n.transmitted()));

        // The disk Windows is installed on (usually C:).
        let sys_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        let disk = self
            .disks
            .iter()
            .find(|d| d.mount_point().to_string_lossy().trim_end_matches(['\\', '/']).eq_ignore_ascii_case(&sys_drive))
            .or_else(|| self.disks.iter().find(|d| d.mount_point() == std::path::Path::new("/")))
            .or_else(|| self.disks.iter().next());
        let (disk_total, disk_free) = disk.map(|d| (d.total_space(), d.available_space())).unwrap_or((0, 0));

        json!({
            "cpu": self.sys.global_cpu_usage(),
            "memUsed": self.sys.used_memory(),
            "memTotal": self.sys.total_memory(),
            "diskUsed": disk_total.saturating_sub(disk_free),
            "diskTotal": disk_total,
            "netDown": (down as f64 / secs).round(),
            "netUp": (up as f64 / secs).round(),
            "uptime": System::uptime(),
        })
    }
}

fn is_virtual_adapter(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == "lo" || n.starts_with("loopback") || n.contains("vethernet") || n.contains("virtualbox") || n.contains("vmware")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_numbers() {
        assert_eq!(battery_from_status(1, 128, 255, u32::MAX)["hasBattery"], false);
        assert_eq!(battery_from_status(1, 255, 255, u32::MAX)["hasBattery"], false);
        assert_eq!(battery_from_status(1, 255, 70, u32::MAX)["charging"], true);
        let b = battery_from_status(0, 1, 55, 3600);
        assert_eq!(b["level"], 0.55);
        assert_eq!(b["charging"], false);
        assert_eq!(b["dischargingTime"], 3600);
        let c = battery_from_status(1, 8 | 1, 80, u32::MAX);
        assert_eq!(c["charging"], true);
        assert!(c["dischargingTime"].is_null());
    }

    #[test]
    fn sampler_runs() {
        let mut s = Sampler::new();
        let v = s.sample();
        assert!(v["memTotal"].as_u64().unwrap() > 0);
        assert!(v["cpu"].as_f64().unwrap() >= 0.0);
    }
}

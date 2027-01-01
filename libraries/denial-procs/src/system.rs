use super::{Battery, CoreLoad, System};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Default)]
pub(crate) struct Meters {
    previous: HashMap<String, (u64, u64)>,
    battery: Option<PathBuf>,
    thermal: Vec<PathBuf>,
    max: HashMap<u32, Option<u32>>,
}
fn dirs(path: &str) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
}
fn text(dir: &Path, key: &str) -> String {
    fs::read_to_string(dir.join(key))
        .unwrap_or_default()
        .trim()
        .into()
}
fn number(dir: &Path, key: &str) -> Option<f32> {
    text(dir, key).parse::<f32>().ok().filter(|v| v.is_finite())
}
impl Meters {
    pub fn discover(&mut self) {
        self.battery = dirs("/sys/class/power_supply").find(|p| {
            text(p, "type") == "Battery"
                && text(p, "scope") != "Device"
                && number(p, "capacity").is_some()
        });
        self.thermal = dirs("/sys/class/thermal")
            .filter(|p| {
                let name = text(p, "type").to_lowercase();
                ["cpu", "soc", "cluster", "x86_pkg", "silver", "gold"]
                    .iter()
                    .any(|s| name.contains(s))
            })
            .collect();
    }
    pub fn read(&mut self) -> io::Result<(System, u64)> {
        let mut s = System::default();
        let ticks = self.cpu(&fs::read_to_string("/proc/stat")?, &mut s)?;
        memory(&fs::read_to_string("/proc/meminfo")?, &mut s)?;
        load(&fs::read_to_string("/proc/loadavg")?, &mut s)?;
        s.battery = self.battery.as_deref().and_then(battery);
        s.temp_cpu = self
            .thermal
            .iter()
            .filter_map(|p| number(p, "temp"))
            .map(|t| t / 1000.)
            .filter(|t| (-50.0..150.).contains(t))
            .reduce(f32::max);
        for core in &mut s.cores {
            let p = PathBuf::from(format!("/sys/devices/system/cpu/cpu{}/cpufreq", core.cpu));
            core.khz = text(&p, "scaling_cur_freq").parse().ok();
            core.max_khz = *self
                .max
                .entry(core.cpu)
                .or_insert_with(|| text(&p, "cpuinfo_max_freq").parse().ok());
        }
        Ok((s, ticks))
    }
    pub fn cpu(&mut self, data: &str, s: &mut System) -> io::Result<u64> {
        let mut ticks = None;
        for line in data.lines().take_while(|l| l.starts_with("cpu")) {
            let mut parts = line.split_ascii_whitespace();
            let key = parts.next().ok_or_else(invalid)?;
            // guest and guest_nice are already included in user and nice.
            let mut total = 0;
            let mut idle = 0;
            for (i, v) in parts.take(8).enumerate() {
                let v = v.parse::<u64>().map_err(|_| invalid())?;
                total += v;
                if i == 3 || i == 4 {
                    idle += v
                }
            }
            let (old, rest) = self
                .previous
                .insert(key.into(), (total, idle))
                .unwrap_or((total, idle));
            let dt = total.saturating_sub(old);
            let load = dt.saturating_sub(idle.saturating_sub(rest)) as f32 / dt.max(1) as f32;
            if key == "cpu" {
                ticks = Some(dt);
                s.cpu = load
            } else {
                s.cores.push(CoreLoad {
                    cpu: key[3..].parse().map_err(|_| invalid())?,
                    load,
                    ..Default::default()
                })
            }
        }
        ticks.ok_or_else(invalid)
    }
}
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid kernel counters")
}
pub(crate) fn memory(data: &str, s: &mut System) -> io::Result<()> {
    let values: HashMap<_, _> = data
        .lines()
        .filter_map(|l| {
            let (key, val) = l.split_once(':')?;
            Some((
                key,
                val.split_whitespace().next()?.parse::<u64>().ok()? * 1024,
            ))
        })
        .collect();
    let get = |key: &str| values.get(key).copied().unwrap_or_default();
    s.mem_total = get("MemTotal");
    if s.mem_total == 0 {
        return Err(invalid());
    }
    let cache = (get("Cached") + get("Buffers") + get("SReclaimable")).saturating_sub(get("Shmem"));
    let available = values
        .get("MemAvailable")
        .copied()
        .unwrap_or(get("MemFree") + cache);
    s.mem_used = s.mem_total.saturating_sub(available);
    s.mem_cache = cache.min(available.saturating_sub(get("MemFree")));
    s.swap_total = get("SwapTotal");
    s.swap_used = s.swap_total.saturating_sub(get("SwapFree"));
    Ok(())
}
pub(crate) fn load(data: &str, s: &mut System) -> io::Result<()> {
    let mut p = data.split_whitespace();
    for v in &mut s.load {
        *v = p.next().and_then(|v| v.parse().ok()).ok_or_else(invalid)?
    }
    s.threads = p
        .next()
        .and_then(|v| v.split_once('/'))
        .and_then(|v| v.1.parse().ok())
        .ok_or_else(invalid)?;
    Ok(())
}
pub(crate) fn battery(path: &Path) -> Option<Battery> {
    let read = |k| number(path, k);
    let current = read("current_now").map(f32::abs);
    let power = read("power_now")
        .map(f32::abs)
        .or_else(|| Some(current? * read("voltage_now")? / 1e6));
    let status = text(path, "status");
    let charging = matches!(status.as_str(), "Charging" | "Full");
    let seconds = read("time_to_empty_now")
        .or_else(|| Some(3600. * read("energy_now")? / power?))
        .or_else(|| Some(3600. * read("charge_now")? / current?));
    Some(Battery {
        percent: read("capacity")?.clamp(0., 100.),
        watts: power.map(|p| p / 1e6),
        time_left: seconds
            .filter(|s| !charging && *s > 0.)
            .and_then(|s| Duration::try_from_secs_f32(s.round()).ok()),
        temp: read("temp").map(|t| t / 10.),
        charging,
        estimate_since: Default::default(),
    })
}

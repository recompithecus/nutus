use super::{
    DenialState, Group, Pid, Proc, Sample, Source, desktop::Catalog, groups, system::Meters,
    windows,
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Read},
    path::Path,
    time::Instant,
};

#[derive(Default)]
pub struct ProcSource {
    meters: Meters,
    catalog: Catalog,
    users: HashMap<u32, String>,
    tick: u64,
    last: Option<Instant>,
    pub(crate) cache: HashMap<Pid, Info>,
    pub(crate) groups: Vec<Group>,
    pub(crate) windows: windows::Windows,
    estimate_since: super::EstimateSince,
    was_charging: bool,
    energy: HashMap<String, f64>,
    total_energy: f64,
}
#[derive(Default)]
pub(crate) struct Info {
    pub start: u64,
    pub uid: u32,
    pub cgroup: String,
    cmdline: Vec<String>,
    exe: Option<std::path::PathBuf>,
    name: String,
    ticks: u64,
    drm: Vec<u32>,
    engines: HashMap<String, u64>,
    seen: u64,
}
pub(crate) struct Stat {
    pub p: Proc,
    pub start: u64,
    pub ticks: u64,
}
pub(crate) fn stat(data: &str, page: u64) -> Option<Stat> {
    let (pid, rest) = data.split_once(" (")?;
    let (name, fields) = rest.rsplit_once(") ")?;
    let mut f = fields.split_ascii_whitespace();
    let state = f.next()?.chars().next()?;
    let ppid = f.next()?.parse().ok()?;
    let user: u64 = f.nth(9)?.parse().ok()?;
    let system: u64 = f.next()?.parse().ok()?;
    let nice = f.nth(3)?.parse().ok()?;
    let threads = f.next()?.parse().ok()?;
    let start = f.nth(1)?.parse().ok()?;
    let rss = f.nth(1)?.parse::<u64>().ok()?.checked_mul(page)?;
    Some(Stat {
        p: Proc {
            pid: pid.parse().ok()?,
            ppid,
            state,
            name: name.into(),
            nice,
            threads,
            rss,
            ..Default::default()
        },
        start,
        ticks: user.checked_add(system)?,
    })
}
pub(crate) fn uid(data: &str) -> Option<u32> {
    data.lines()
        .find_map(|l| l.strip_prefix("Uid:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}
pub(crate) fn cgroup(data: &str) -> Option<&str> {
    data.lines()
        .find_map(|l| l.strip_prefix("0::"))
        .or_else(|| {
            data.lines()
                .find_map(|l| l.split_once(":name=systemd:").map(|(_, v)| v))
        })
}
pub(crate) fn args(data: &[u8]) -> Vec<String> {
    data.strip_suffix(&[0])
        .unwrap_or(data)
        .split(|b| *b == 0)
        .filter(|_| !data.is_empty())
        .map(|s| String::from_utf8_lossy(s).into_owned())
        .collect()
}
fn file(path: &Path, key: &str) -> String {
    fs::read_to_string(path.join(key)).unwrap_or_default()
}
impl Info {
    fn refresh(&mut self, path: &Path, p: &Proc) {
        self.uid = uid(&file(path, "status")).unwrap_or(u32::MAX);
        self.cgroup = cgroup(&file(path, "cgroup")).unwrap_or_default().into();
        self.name = p.name.clone();
        let mut data = vec![];
        if let Ok(f) = fs::File::open(path.join("cmdline")) {
            let _ = f.take(65536).read_to_end(&mut data);
        }
        self.cmdline = args(&data);
        self.exe = fs::read_link(path.join("exe")).ok();
        self.drm = fs::read_dir(path.join("fd"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let fd = e.file_name().to_str()?.parse().ok()?;
                fs::read_link(e.path())
                    .ok()?
                    .starts_with("/dev/dri")
                    .then_some(fd)
            })
            .collect();
    }
    fn gpu(&mut self, path: &Path, elapsed: f32, seen: &mut HashSet<String>) -> Option<f32> {
        if self.drm.is_empty() {
            self.engines.clear();
            return None;
        }
        let mut current = HashMap::new();
        let mut delta = None;
        for fd in &self.drm {
            let text = file(path, &format!("fdinfo/{fd}"));
            let Some((client, ticks)) = fdinfo(&text) else {
                continue;
            };
            let key = client.unwrap_or_else(|| format!("{}:{fd}", path.display()));
            if seen.insert(key.clone())
                && let Some(old) = self.engines.get(&key)
            {
                *delta.get_or_insert(0u64) += ticks.saturating_sub(*old)
            }
            current.insert(key, ticks);
        }
        self.engines = current;
        delta
            .filter(|_| elapsed > 0.)
            .map(|d| (d as f32 / 1e9 / elapsed).min(1.))
    }
}
pub(crate) fn fdinfo(data: &str) -> Option<(Option<String>, u64)> {
    let mut ticks = None;
    let mut driver = "";
    let mut client = None;
    for line in data.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        match key {
            "drm-pdev" | "drm-driver" => driver = value.trim(),
            "drm-client-id" => client = Some(value.trim()),
            k if k.starts_with("drm-engine-") && !k.starts_with("drm-engine-capacity-") => {
                let ns = value
                    .trim()
                    .strip_suffix("ns")?
                    .trim()
                    .parse::<u64>()
                    .ok()?;
                ticks = Some(ticks.unwrap_or(0u64).checked_add(ns)?)
            }
            _ => {}
        }
    }
    Some((client.map(|id| format!("{driver}:{id}")), ticks?))
}
impl ProcSource {
    pub fn new() -> Self {
        Self::default()
    }
    fn discover(&mut self) {
        self.meters.discover();
        self.users = fs::read_to_string("/etc/passwd")
            .unwrap_or_default()
            .lines()
            .filter_map(|l| {
                let mut f = l.split(':');
                let name = f.next()?;
                Some((f.nth(1)?.parse().ok()?, name.into()))
            })
            .collect();
        self.catalog = Catalog::read();
    }
    fn processes(&mut self, total: u64, elapsed: f32) -> io::Result<Vec<Proc>> {
        // SAFETY: sysconf reads a scalar constant, no pointers.
        let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64;
        let mut clients = HashSet::new();
        let mut out = Vec::with_capacity(self.cache.len());
        for entry in fs::read_dir("/proc")?.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.parse::<Pid>().ok())
            else {
                continue;
            };
            let path = entry.path();
            let Ok(bytes) = fs::read(path.join("stat")) else {
                continue;
            };
            let Some(Stat {
                mut p,
                start,
                ticks,
            }) = stat(&String::from_utf8_lossy(&bytes), page)
            else {
                continue;
            };
            let info = self.cache.entry(pid).or_default();
            if info.start != start || info.seen == 0 {
                *info = Info {
                    start,
                    ticks,
                    ..Default::default()
                };
            }
            // Stagger relatively stable metadata and descriptor discovery over 30 ticks.
            if info.name != p.name
                || info.seen == 0
                || (self.tick + u64::from(pid)).is_multiple_of(30)
            {
                info.refresh(&path, &p)
            }
            info.seen = self.tick;
            p.start_time = start;
            p.uid = info.uid;
            p.user = self.users.get(&p.uid).cloned().unwrap_or_else(|| {
                if p.uid == u32::MAX {
                    "Unknown".into()
                } else {
                    p.uid.to_string()
                }
            });
            p.cmdline = info.cmdline.clone();
            p.exe = info.exe.clone();
            p.gpu = info.gpu(&path, elapsed, &mut clients);
            if total > 0 {
                p.cpu = (ticks.saturating_sub(info.ticks) as f32 / total as f32).min(1.)
            }
            info.ticks = ticks;
            out.push(p);
        }
        self.cache.retain(|_, i| i.seen == self.tick);
        out.sort_unstable_by_key(|p| p.pid);
        Ok(out)
    }
    pub(crate) fn battery_shares(
        &mut self,
        battery: &mut super::Battery,
        seconds: f32,
        cores: usize,
    ) {
        let unplugged = self.was_charging && !battery.charging;
        self.was_charging = battery.charging;
        if unplugged {
            self.estimate_since = super::EstimateSince::Unplugged;
        }
        battery.estimate_since = self.estimate_since;
        // Do not count the sample spanning a charge transition.
        if battery.charging || unplugged {
            self.energy.clear();
            self.total_energy = 0.;
            for group in &mut self.groups {
                group.battery_est = None;
            }
            return;
        }
        // Rows for windows sharing a process tree show the same live counters.
        // Split the estimated work between them rather than counting it twice.
        let mut rows = HashMap::new();
        for g in &self.groups {
            *rows.entry(g.share_key).or_insert(0u32) += 1;
        }
        for g in &self.groups {
            let work = (g.cpu * cores as f32 + g.gpu.unwrap_or_default()) as f64 * seconds as f64
                / f64::from(rows[&g.share_key]);
            if work > 0. {
                *self.energy.entry(g.id.clone()).or_default() += work;
                self.total_energy += work;
            }
        }
        if self.total_energy > 0. {
            for g in &mut self.groups {
                g.battery_est = Some(
                    (self.energy.get(&g.id).copied().unwrap_or_default() / self.total_energy)
                        as f32,
                );
            }
        }
    }
}
impl Source for ProcSource {
    fn sample(&mut self) -> io::Result<Sample> {
        if self.tick.is_multiple_of(300) {
            self.discover()
        }
        let at = Instant::now();
        let (mut system, total) = self.meters.read()?;
        self.tick += 1;
        let seconds = self
            .last
            .replace(at)
            .map_or(0., |t| at.duration_since(t).as_secs_f32());
        let procs = self.processes(total, seconds)?;
        system.gpu = procs
            .iter()
            .filter_map(|p| p.gpu)
            .reduce(|a, b| (a + b).min(1.));
        let details = windows::read();
        let denial =
            details
                .as_ref()
                .map_or(DenialState::Unavailable, |w| DenialState::Available {
                    windows: w.windows.len(),
                });
        self.windows = details.unwrap_or_default();
        self.groups = groups::collect(
            &procs,
            |pid| self.cache[&pid].cgroup.as_str(),
            &self.windows,
            &self.catalog,
            denial == DenialState::Unavailable,
        );
        if let Some(b) = &mut system.battery {
            self.battery_shares(b, seconds, system.cores.len())
        }
        Ok(Sample {
            at,
            system,
            groups: self.groups.clone(),
            procs,
            denial,
        })
    }
}

use super::*;
use Kind::*;
#[derive(Clone)]
pub struct FakeSource {
    seed: u64,
    tick: u64,
    start: Instant,
}
impl Default for FakeSource {
    fn default() -> Self {
        Self::new(0)
    }
}
impl FakeSource {
    pub fn new(seed: u64) -> Self {
        static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
        Self {
            seed,
            tick: 0,
            start: *START,
        }
    }
}
// Label, kind, leader, count, uid, process, unit, phone %, MB, GPU %.
type Row = (
    &'static str,
    Kind,
    Pid,
    u32,
    u32,
    &'static str,
    &'static str,
    f32,
    u64,
    u32,
);
#[rustfmt::skip]
const ROWS:&[Row]=&[
("Hades",Game,903941,17,56774,"Hades.exe","korri-game-5631ec71191428399abcf4f75e27ae80.service",25.,3300,54),
("Forgerie",App,21172,12,1000,"chromium","",6.,1900,9),
("Teams",Android,826472,2,10119,"com.microsoft.teams","",0.5,488,1),
("Telegram",Android,826625,3,10117,"org.telegram.messenger","",1.8,254,2),
("Signal",Android,826737,2,10110,"org.thoughtcrime.securesms","",0.1,459,0),
("Maps",Android,826308,1,10108,"com.google.android.apps.maps","",0.,351,0),
("Korri",Background,1476,8,56774,"korrid","korrid.service",0.8,675,0),
("Syncthing",Background,1390,2,1000,"syncthing","syncthing.service",0.4,96,0),
("Your session",Background,1878,9,1000,"systemd","user@1000.service",0.3,204,0),
("PipeWire",Background,1931,3,1000,"pipewire","pipewire.service",0.2,58,0),
("Denial",System,1980,2,1000,"deniald","",2.1,274,8),
("systemd",System,1,1,0,"systemd","",0.2,21,0),
("NetworkManager",System,1075,1,0,"NetworkManager","NetworkManager.service",0.2,31,0),
("Android system",Android,824638,80,0,"init","",0.3,3200,0),
("Kernel threads",System,2,412,0,"kthreadd","",0.1,0,0)];
impl Source for FakeSource {
    fn sample(&mut self) -> Result<Sample, SourceError> {
        let at = self.start + Duration::from_secs(self.tick);
        self.tick += 1;
        let mut groups = vec![];
        let mut procs = vec![];
        for &(name, kind, leader, n, uid, comm, unit, percent, mb, gpu) in ROWS {
            self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let cpu = percent * (0.0098 + 0.0004 * (self.seed >> 32) as f32 / u32::MAX as f32);
            let user = match uid {
                1000 => "simon".into(),
                0 => "root".into(),
                56774 => "korri".into(),
                _ => uid.to_string(),
            };
            let mut pids = vec![];
            let mem = mb * 1_000_000;
            for i in 0..n {
                let pid = if i == 0 {
                    leader
                } else {
                    50000 + procs.len() as u32
                };
                pids.push(pid);
                let command = match (kind, i) {
                    (Game, 1) => "steam.exe",
                    (Game, 2..) => "winedevice.exe",
                    (_, 1..) if leader == 2 => "kworker",
                    _ => comm,
                };
                let mut cmdline = vec![command.into()];
                if kind == App {
                    cmdline.push(
                        if i == 0 {
                            "--app=https://forgerie.local"
                        } else {
                            "--type=renderer"
                        }
                        .into(),
                    )
                }
                let share = if n == 1 {
                    1.
                } else if i == 0 {
                    0.8
                } else {
                    0.2 / (n - 1) as f32
                };
                procs.push(Proc {
                    pid,
                    start_time: pid.into(),
                    ppid: if i > 0 {
                        leader
                    } else {
                        match leader {
                            1 | 2 => 0,
                            21172 => 1980,
                            _ if kind == Android => 824638,
                            _ => 1,
                        }
                    },
                    user: user.clone(),
                    uid,
                    nice: if leader == 1980 { -10 } else { 0 },
                    state: if cpu * share > 0.02 { 'R' } else { 'S' },
                    cpu: cpu * share,
                    rss: mem / n as u64 + if i == 0 { mem % n as u64 } else { 0 },
                    threads: if leader == 2 { 1 } else { 16 },
                    name: command.into(),
                    cmdline,
                    exe: None,
                    gpu: (gpu > 0).then_some(gpu as f32 * share / 100.),
                });
            }
            let system = name == "Android system";
            groups.push(Group {
                id: if system { ANDROID_SYSTEM } else { name }.into(),
                shared: false,
                share_key: Target {
                    pid: leader,
                    start_time: leader.into(),
                    uid,
                },
                kind,
                name: name.into(),
                app_id: (matches!(kind, Android | App) && !system).then(|| comm.into()),
                icon: None,
                // The mock-up's open apps: every app but Android's own.
                window: (matches!(kind, App | Game | Android) && !system).then(|| OpenWindow {
                    id: leader.to_string(),
                    title: Some(name.into()),
                }),
                targets: if (matches!(kind, App | Android | Game) && !system)
                    || matches!(name, "Syncthing" | "PipeWire" | "NetworkManager")
                {
                    pids.iter()
                        .map(|&pid| Target {
                            pid,
                            start_time: pid.into(),
                            uid,
                        })
                        .collect()
                } else {
                    vec![]
                },
                manager: if uid == 1000 {
                    Manager::User(uid)
                } else {
                    Manager::System
                },
                pids,
                unit: (!unit.is_empty()).then(|| unit.into()),
                user,
                cpu,
                mem,
                gpu: (gpu > 0).then_some(gpu as f32 / 100.),
                battery_est: Some(cpu * 2.),
                facts: Facts {
                    paused: name == "Telegram",
                    keeps_awake: (name == "Teams").then(|| "media".into()),
                    game_floor: (kind == Game).then_some(Floor {
                        tid: 903941,
                        util_min: 615,
                    }),
                    korri: kind == Game,
                },
            });
        }
        let system = phone(&groups);
        Ok(Sample {
            at,
            system,
            groups,
            procs,
            denial: DenialState::Available { windows: 4 },
        })
    }
}
fn phone(groups: &[Group]) -> super::System {
    super::System {
        cpu: groups.iter().map(|g| g.cpu).sum(),
        cores: (0..8)
            .map(|cpu| CoreLoad {
                cpu,
                load: if cpu < 6 { 0.22 } else { 0.86 },
                khz: Some(if cpu < 6 { 2227200 } else { 2438400 }),
                max_khz: Some(if cpu < 6 { 3628800 } else { 4608000 }),
            })
            .collect(),
        mem_total: 23201964 * 1024,
        mem_used: 11541468 * 1024,
        mem_cache: 10000000 * 1024,
        swap_total: 11600892 * 1024,
        swap_used: 192 * 1024,
        gpu: Some(0.74),
        battery: Some(Battery {
            percent: 67.,
            watts: Some(5.4),
            time_left: Some(Duration::from_secs(9000)),
            temp: Some(37.),
            charging: false,
            estimate_since: EstimateSince::Unplugged,
        }),
        temp_cpu: Some(54.),
        load: [2.93, 2.85, 1.86],
        threads: 2789,
    }
}
#[test]
fn repeatable() {
    let mut a = FakeSource::new(7);
    let mut b = FakeSource::new(7);
    for _ in 0..3 {
        let s = a.sample().unwrap();
        assert_eq!(s.procs.len(), 555);
        assert_eq!(s, b.sample().unwrap());
    }
}

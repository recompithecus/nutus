use super::{
    Group, Kind, Pid, Proc,
    desktop::Catalog,
    windows::{Window, Windows},
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

pub(crate) fn unit(path: &str) -> Option<&str> {
    path.rsplit('/')
        .find(|s| s.ends_with(".service") || s.ends_with(".scope"))
}
fn session(path: &str) -> Option<&str> {
    let name = unit(path)?.strip_suffix(".service")?;
    let id = name.strip_prefix("korri-game-")?;
    (!id.starts_with("audio-") && path.split('/').any(|s| s == "korri-games.slice")).then_some(id)
}
fn title(ps: &[&Proc]) -> String {
    for p in ps {
        for arg in p
            .cmdline
            .iter()
            .filter(|a| a.starts_with('{') && a.contains("\"install\""))
        {
            if let Ok(data) = serde_json::from_str::<serde_json::Value>(arg)
                && let Some(name) = data["game"]["install"]
                    .as_str()
                    .and_then(|s| Path::new(s).file_name()?.to_str())
            {
                return name.into();
            }
        }
    }
    let main = ps
        .iter()
        .filter(|p| p.name.ends_with(".exe"))
        .max_by_key(|p| p.rss)
        .copied()
        .unwrap_or(ps[0]);
    main.name.trim_end_matches(".exe").into()
}
fn package(p: &Proc) -> Option<&str> {
    let id = p.cmdline.first()?.split(':').next()?;
    (id.contains('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_')))
    .then_some(id)
}

struct Index<'a> {
    by_pid: HashMap<Pid, &'a Proc>,
    windows: &'a Windows,
    catalog: &'a Catalog,
    fallback: bool,
    games: HashSet<&'a str>,
}
impl<'a> Index<'a> {
    fn ancestors(&self, p: &'a Proc) -> impl Iterator<Item = &'a Proc> + '_ {
        std::iter::successors(Some(p), |p| self.by_pid.get(&p.ppid).copied()).take(64)
    }
    fn window(&self, pid: Pid) -> Option<&Window> {
        self.windows.windows.iter().find(|w| w.pid == Some(pid))
    }
    fn key(&self, p: &'a Proc, path: &str) -> String {
        let service = unit(path).unwrap_or_default();
        if let Some(id) = session(path) {
            return format!("game:{id}");
        }
        for prefix in ["korri-game-audio-", "korri-steam-host-"] {
            if let Some(id) = service
                .strip_prefix(prefix)
                .and_then(|s| s.strip_suffix(".service"))
                && self.games.contains(id)
            {
                return format!("game:{id}");
            }
        }
        // The compositor sees Korri's nested Sway, not the Wine client inside it.
        if self.games.len() == 1 && service == "korri-compositor.service" {
            return format!("game:{}", self.games.iter().next().unwrap());
        }
        if let Some(root) = self.ancestors(p).find(|a| self.window(a.pid).is_some()) {
            return format!("window:{}", root.pid);
        }
        if p.pid == 2 || p.ppid == 2 {
            return "kernel".into();
        }
        if p.name == "deniald" {
            return format!("denial:{}", p.pid);
        }
        if self.ancestors(p).any(|a| {
            a.name == "init"
                && a.pid != 1
                && (path.contains("droidloom")
                    || a.cmdline.first().is_some_and(|s| s == "/init")
                    || self
                        .ancestors(p)
                        .any(|a| a.name == "main" || a.name.starts_with("zygote")))
        }) || path.contains("droidloom") && p.uid >= 10000
        {
            if let Some(id) = self
                .ancestors(p)
                .take_while(|a| a.uid == p.uid)
                .filter_map(package)
                .last()
            {
                return format!("android:{}:{id}", p.uid);
            }
            return "droidloom".into();
        }
        if service.starts_with("korri-") || service == "korrid.service" {
            return "korri".into();
        }
        if self.fallback
            && let Some(a) = self
                .ancestors(p)
                .take_while(|a| a.uid == p.uid && a.name != "deniald")
                .filter(|a| self.catalog.get(&a.name).is_some())
                .last()
        {
            return format!("desktop:{}", a.pid);
        }
        if !service.is_empty() {
            return format!(
                "unit:{}",
                path.split_once(service).unwrap().0.to_owned() + service
            );
        }
        format!("pid:{}", p.pid)
    }
    fn group(&self, id: String, mut ps: Vec<&Proc>, path: impl Fn(Pid) -> &'a str) -> Group {
        let key = id.split(':').next().unwrap();
        let leader = match key {
            "window" | "desktop" => ps.iter().position(|p| id.ends_with(&format!(":{}", p.pid))),
            "game" => ps.iter().position(|p| session(path(p.pid)).is_some()),
            _ => ps.iter().position(|p| !ps.iter().any(|a| a.pid == p.ppid)),
        }
        .unwrap_or(0);
        ps.swap(0, leader);
        let p = ps[0];
        let service = unit(path(p.pid));
        let window = self.window(p.pid);
        let app_id = match key {
            "android" => id.rsplit(':').next().map(str::to_owned),
            "desktop" => self.catalog.get(&p.name).map(|e| e.id.clone()),
            _ => window
                .and_then(|w| w.app_id.clone())
                .filter(|s| !s.is_empty()),
        };
        let entry = app_id
            .as_deref()
            .and_then(|s| self.catalog.get(s))
            .or_else(|| self.catalog.get(&p.name));
        let (kind, name) = match key {
            "game" => (Kind::Game, title(&ps)),
            "android" => (
                Kind::Android,
                entry
                    .map(|e| e.name.clone())
                    .unwrap_or_else(|| app_id.clone().unwrap()),
            ),
            "window" | "desktop" => (
                Kind::App,
                entry
                    .map(|e| e.name.clone())
                    .or_else(|| {
                        window
                            .and_then(|w| w.title.clone())
                            .filter(|s| !s.is_empty())
                    })
                    .or_else(|| app_id.clone())
                    .unwrap_or_else(|| p.name.clone()),
            ),
            "denial" => (Kind::System, "Denial".into()),
            "droidloom" => (Kind::System, "Droidloom".into()),
            "kernel" => (Kind::System, "Kernel threads".into()),
            "korri" => (Kind::Background, "Korri".into()),
            "unit" if service.is_some_and(|s| s.starts_with("syncthing")) => {
                (Kind::Background, "Syncthing".into())
            }
            "unit" if path(p.pid).contains("/user.slice/") && p.uid >= 1000 => {
                let name = service.unwrap();
                (
                    Kind::Background,
                    if name.starts_with("user@") || name.starts_with("session-") {
                        "Your session".into()
                    } else {
                        name.trim_end_matches(".service")
                            .trim_end_matches(".scope")
                            .into()
                    },
                )
            }
            _ => (Kind::System, p.name.clone()),
        };
        let pids: Vec<_> = ps.iter().map(|p| p.pid).collect();
        let mut facts = super::Facts {
            korri: kind == Kind::Game,
            ..Default::default()
        };
        let belongs = |pid: Option<Pid>, win: &Option<serde_json::Value>| {
            pid.is_some_and(|pid| pids.contains(&pid))
                || self.windows.windows.iter().any(|w| {
                    Some(&w.id) == win.as_ref() && w.pid.is_some_and(|pid| pids.contains(&pid))
                })
        };
        let mut own = self
            .windows
            .windows
            .iter()
            .filter(|w| w.pid.is_some_and(|pid| pids.contains(&pid)))
            .peekable();
        facts.paused = own.peek().is_some() && own.all(|w| w.paused);
        facts.keeps_awake = self
            .windows
            .idle_inhibitors
            .iter()
            .find(|i| belongs(i.pid, &i.window))
            .map(|i| i.why.clone());
        facts.game_floor = self
            .windows
            .game
            .as_ref()
            .filter(|g| belongs(g.pid, &g.window))
            .and_then(|g| {
                g.floors.iter().max_by_key(|f| match f {
                    super::Floor::Frequency { min_khz, .. } => *min_khz,
                    super::Floor::Utilization { util_min, .. } => *util_min,
                })
            })
            .copied();
        Group {
            kind,
            name,
            app_id,
            icon: entry.and_then(|e| e.icon.clone()),
            pids,
            unit: service
                .filter(|s| {
                    s.ends_with(".service")
                        && !matches!(
                            key,
                            "korri" | "android" | "droidloom" | "window" | "desktop" | "denial"
                        )
                })
                .map(str::to_owned),
            user: p.user.clone(),
            cpu: ps.iter().map(|p| p.cpu).sum::<f32>().min(1.),
            mem: ps.iter().map(|p| p.rss).sum(),
            gpu: ps
                .iter()
                .filter_map(|p| p.gpu)
                .reduce(|a, b| (a + b).min(1.)),
            battery_est: None,
            facts,
            id,
        }
    }
}
pub(crate) fn collect<'a>(
    ps: &'a [Proc],
    path: impl Fn(Pid) -> &'a str + Copy,
    windows: &'a Windows,
    catalog: &'a Catalog,
    fallback: bool,
) -> Vec<Group> {
    let idx = Index {
        by_pid: ps.iter().map(|p| (p.pid, p)).collect(),
        windows,
        catalog,
        fallback,
        games: ps.iter().filter_map(|p| session(path(p.pid))).collect(),
    };
    let mut buckets = HashMap::<String, Vec<&Proc>>::new();
    for p in ps {
        buckets.entry(idx.key(p, path(p.pid))).or_default().push(p)
    }
    let mut groups: Vec<_> = buckets
        .into_iter()
        .map(|(id, ps)| idx.group(id, ps, path))
        .collect();
    groups.sort_unstable_by_key(|g| g.pids[0]);
    groups
}

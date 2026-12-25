use super::{
    ANDROID_SYSTEM, Group, Kind, Pid, Proc,
    desktop::Catalog,
    names,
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
            // A package is an app when the launcher lists it or it has a
            // window. Every other process of the container is Android's own.
            if let Some(id) = self
                .ancestors(p)
                .take_while(|a| a.uid == p.uid)
                .filter_map(package)
                .last()
                && (self.catalog.get(id).is_some()
                    || self
                        .windows
                        .windows
                        .iter()
                        .any(|w| w.app_id.as_deref() == Some(id)))
            {
                return format!("android:{}:{id}", p.uid);
            }
            return ANDROID_SYSTEM.into();
        }
        if service.starts_with("korri-") || service == "korrid.service" {
            return "korri".into();
        }
        // A service's child process is not part of an ancestor app's kill tree.
        if !service.ends_with(".service")
            && let Some(root) = self.ancestors(p).find(|a| self.window(a.pid).is_some())
        {
            return format!("window:{}", root.pid);
        }
        if self.fallback
            && !service.ends_with(".service")
            && let Some(a) = self
                .ancestors(p)
                .take_while(|a| a.uid == p.uid && a.name != "deniald")
                .filter(|a| names::entry(self.catalog, a, None, None).is_some())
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
    fn group(
        &self,
        id: &str,
        mut ps: Vec<&'a Proc>,
        path: impl Fn(Pid) -> &'a str + Copy,
        window: Option<&Window>,
    ) -> Group {
        let key = if id == ANDROID_SYSTEM {
            "androidsys"
        } else {
            id.split(':').next().unwrap()
        };
        let leader = match key {
            "window" | "desktop" => ps.iter().position(|p| id.ends_with(&format!(":{}", p.pid))),
            "game" => ps.iter().position(|p| session(path(p.pid)).is_some()),
            _ => ps.iter().position(|p| !ps.iter().any(|a| a.pid == p.ppid)),
        }
        .unwrap_or(0);
        ps.swap(0, leader);
        let p = ps[0];
        let service = unit(path(p.pid));

        let app_id = match key {
            "android" => id.rsplit(':').next().map(str::to_owned),
            "desktop" => names::entry(self.catalog, p, None, None).map(|e| e.id.clone()),
            _ => window
                .and_then(|w| w.app_id.clone())
                .filter(|s| !s.is_empty()),
        };
        let entry = names::entry(self.catalog, p, app_id.as_deref(), service);
        let (kind, name) = match key {
            "game" => (Kind::Game, title(&ps)),
            "android" => (
                Kind::Android,
                names::label(entry, window).unwrap_or_else(|| app_id.clone().unwrap()),
            ),
            "window" | "desktop" => (Kind::App, names::app(entry, p, window, service)),
            "denial" => (Kind::System, "Denial".into()),
            "androidsys" => (Kind::Android, "Android system".into()),
            "kernel" => (Kind::System, "Kernel threads".into()),
            "korri" => (Kind::Background, "Korri".into()),
            "unit" if window.is_some() => (Kind::App, names::app(entry, p, window, service)),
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
                        names::service(p, service)
                    },
                )
            }
            _ => (Kind::System, names::service(p, service)),
        };
        let pids: Vec<_> = ps.iter().map(|p| p.pid).collect();
        let (manager, unit, targets) = self.action_scope(key, &ps, path);
        let facts = self.facts(kind, &pids, window);
        let id = window.map_or_else(|| id.to_string(), |w| format!("window:{}", w.key()));
        Group {
            kind,
            name,
            app_id,
            icon: entry.and_then(|e| e.icon.clone()),
            window: window.map(|w| super::OpenWindow {
                id: w.key(),
                title: w.title.clone().filter(|t| !t.trim().is_empty()),
            }),
            shared: false,
            share_key: p.target(),
            targets,
            manager,
            pids,
            unit,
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
    fn facts(&self, kind: Kind, pids: &[Pid], window: Option<&Window>) -> super::Facts {
        // A window-specific fact takes precedence over shared process identity.
        let belongs = |pid: Option<Pid>, id: &Option<serde_json::Value>| match id {
            Some(id) => window.is_some_and(|w| w.id == *id),
            None => pid.is_some_and(|pid| pids.contains(&pid)),
        };
        super::Facts {
            korri: kind == Kind::Game,
            paused: window.is_some_and(|w| w.paused),
            // What keeps the screen on comes before what only keeps the
            // system awake; an inhibitor on a hidden window holds nothing.
            keeps_awake: self
                .windows
                .idle_inhibitors
                .iter()
                .filter(|i| i.active)
                .find(|i| belongs(i.pid, &i.window))
                .map(|i| i.why.clone())
                .or_else(|| {
                    let holds = &self.windows.sleep_holds;
                    let hold = holds.iter().find(|h| belongs(h.pid, &None))?;
                    Some(hold.why.clone())
                }),
            game_floor: self
                .windows
                .game
                .as_ref()
                .filter(|g| belongs(g.pid, &g.window))
                .and_then(|g| g.floors.iter().max_by_key(|f| f.util_min))
                .copied(),
        }
    }
    fn action_scope(
        &self,
        key: &str,
        ps: &[&'a Proc],
        path: impl Fn(Pid) -> &'a str,
    ) -> (super::Manager, Option<String>, Vec<super::Target>) {
        let root = ps[0];
        let cgroup = path(root.pid);
        let manager = manager(cgroup);
        let none = (manager, None, vec![]);
        if protected(root) || root.uid == u32::MAX || cgroup.is_empty() {
            return none;
        }
        match key {
            "game" | "unit" => {
                let Some(service) =
                    unit(cgroup).filter(|s| s.ends_with(".service") && !s.starts_with("user@"))
                else {
                    return none;
                };
                if matches!(
                    service,
                    "deniald.service" | "korri-compositor.service" | "droidloom.service"
                ) {
                    return none;
                }
                let members: Vec<_> = ps
                    .iter()
                    .filter(|p| {
                        unit(path(p.pid)) == Some(service) && self::manager(path(p.pid)) == manager
                    })
                    .collect();
                if members.iter().any(|p| protected(p) || p.uid == u32::MAX) {
                    return none;
                }
                (
                    manager,
                    Some(service.to_owned()),
                    members.iter().map(|p| p.target()).collect(),
                )
            }
            "android" | "desktop" | "window" => {
                let targets = ps
                    .iter()
                    .filter(|p| {
                        self.ancestors(p)
                            .take_while(|a| {
                                a.uid == root.uid && !protected(a) && path(a.pid) == cgroup
                            })
                            .any(|a| a.pid == root.pid)
                    })
                    .map(|p| p.target())
                    .collect();
                (manager, None, targets)
            }
            _ => none,
        }
    }
}
fn protected(p: &Proc) -> bool {
    p.pid <= 2
        || matches!(
            p.name.as_str(),
            "deniald"
                | "sway"
                | "weston"
                | "kwin_wayland"
                | "gnome-shell"
                | "gamescope"
                | "Xwayland"
                | "korri-compositor"
                | "systemd"
        )
}
pub(crate) fn manager(path: &str) -> super::Manager {
    path.split('/')
        .find_map(|s| {
            s.strip_prefix("user@")?
                .strip_suffix(".service")?
                .parse()
                .ok()
        })
        .map_or(super::Manager::System, super::Manager::User)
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
    let mut owner = HashMap::new();
    for p in ps {
        let key = idx.key(p, path(p.pid));
        owner.insert(p.pid, key.clone());
        buckets.entry(key).or_default().push(p)
    }
    let mut attached = attach(&windows.windows, &owner, path);
    let mut groups = vec![];
    for (id, ps) in buckets {
        let windows = attached.remove(&id).unwrap_or_default();
        if windows.is_empty() {
            groups.push(idx.group(&id, ps, path, None));
            continue;
        }
        let first = groups.len();
        for w in windows {
            groups.push(idx.group(&id, ps.clone(), path, Some(w)));
        }
        if groups.len() - first > 1 {
            for group in &mut groups[first..] {
                group.shared = true;
            }
        }
    }
    groups.sort_unstable_by(|a, b| (a.pids[0], &a.id).cmp(&(b.pids[0], &b.id)));
    groups
}
/// Which bucket each window belongs to: its process's, except that
/// Droidloom shows every Android window from its own bridge process. Such a
/// window's app_id names the package whose row it is (contract §7).
fn attach<'w, 'a>(
    windows: &'w [Window],
    owner: &HashMap<Pid, String>,
    path: impl Fn(Pid) -> &'a str,
) -> HashMap<String, Vec<&'w Window>> {
    let packages: HashMap<&str, &str> = owner
        .values()
        .filter_map(|k| Some((k.strip_prefix("android:")?.split_once(':')?.1, k.as_str())))
        .collect();
    let mut out = HashMap::<String, Vec<&Window>>::new();
    for w in windows {
        let Some((pid, bucket)) = w.pid.and_then(|pid| Some((pid, owner.get(&pid)?))) else {
            continue;
        };
        let package = w
            .app_id
            .as_deref()
            .filter(|_| path(pid).contains("droidloom"))
            .and_then(|id| packages.get(id).copied());
        out.entry(package.unwrap_or(bucket).to_owned())
            .or_default()
            .push(w);
    }
    out
}

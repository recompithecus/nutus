//! Keep ordering separate from readings. A tick can replace every value without moving a row.
use crate::plan::Col;
use crate::tuning::Settings;
use denial_procs::*;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    time::{Duration, Instant},
};
pub const HISTORY: usize = 90;
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Tab {
    #[default]
    Apps,
    Processes,
    Graphs,
}
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum Key {
    Group(GroupId),
    Process(Pid),
}
#[derive(Clone, Debug, Default)]
pub struct Values {
    pub cpu: f32,
    pub mem: u64,
    pub gpu: Option<f32>,
    pub battery: Option<f32>,
}
impl From<Usage> for Values {
    fn from(u: Usage) -> Self {
        Self {
            cpu: u.cpu,
            mem: u.mem,
            gpu: u.gpu,
            battery: u.battery_est,
        }
    }
}
impl Values {
    pub fn share(&self, c: Col, total: u64) -> Option<f32> {
        match c {
            Col::Memory => Some(self.mem as f32 / total.max(1) as f32),
            Col::Gpu => self.gpu,
            Col::Battery => self.battery,
            _ => Some(self.cpu),
        }
    }
    pub fn text(&self, c: Col) -> String {
        match c {
            Col::Cpu => percent(Some(self.cpu)),
            Col::Memory => gb(self.mem),
            Col::Gpu => percent(self.gpu),
            Col::Battery => estimate(self.battery),
            _ => String::new(),
        }
    }
    /// Zero or unknown: drawn in the secondary colour, as the mock-up's `.zero`.
    pub fn quiet(&self, c: Col) -> bool {
        match c {
            Col::Cpu => self.cpu == 0.,
            Col::Memory => self.mem == 0,
            Col::Gpu => self.gpu.is_none_or(|v| v == 0.),
            Col::Battery => self.battery.is_none_or(|v| v == 0.),
            _ => false,
        }
    }
    /// A section's total for its label. Nothing where no row has a reading;
    /// the battery share says once that it is an estimate.
    pub fn total(&self, c: Col, say_about: bool) -> String {
        match c {
            Col::Gpu if self.gpu.is_none() => String::new(),
            Col::Battery => match self.battery.map(|v| 100. * v) {
                None => String::new(),
                Some(v) if !say_about => estimate(Some(v / 100.)),
                Some(v) if v < 1. => "under 1%".into(),
                Some(v) => format!("about {v:.0}%"),
            },
            _ => self.text(c),
        }
    }
}
pub fn percent(v: Option<f32>) -> String {
    match v.map(|x| 100. * x) {
        None => "–".into(),
        Some(0.) => "0%".into(),
        Some(x) if x < 0.1 => "<0.1%".into(),
        Some(x) if x < 10. => format!("{x:.1}%"),
        Some(x) => format!("{x:.0}%"),
    }
}
/// A battery share is an estimate: a whole number, `<1%` under one.
pub fn estimate(v: Option<f32>) -> String {
    match v.map(|x| 100. * x) {
        None => "–".into(),
        Some(0.) => "0%".into(),
        Some(x) if x < 1. => "<1%".into(),
        Some(x) => format!("{x:.0}%"),
    }
}
pub fn gb(v: u64) -> String {
    if v == 0 {
        return "0 GB".into();
    }
    let n = v as f64 / 1e9;
    if n < 1. {
        format!("{n:.2} GB")
    } else {
        format!("{n:.1} GB")
    }
}
/// The glyph beside a row's Denial fact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Floor,
    Paused,
    Awake,
}
/// The state word, the row's second line and its glyph. The line never
/// repeats its island's name: an Android row says nothing, a service says its
/// unit, and the process count shows only above one.
pub fn fact(g: &Group, api: bool) -> (&'static str, String, Option<Sign>) {
    let f = &g.facts;
    if api && f.game_floor.is_some() {
        return (
            "CPU floor",
            "Game, Denial keeps its CPU up".into(),
            Some(Sign::Floor),
        );
    }
    if api && f.paused {
        return (
            "Paused",
            if g.cpu > 0.01 {
                "Paused, still using CPU"
            } else {
                "Paused in background"
            }
            .into(),
            Some(Sign::Paused),
        );
    }
    if api && f.keeps_awake.is_some() {
        return ("Screen on", "Keeps the screen on".into(), Some(Sign::Awake));
    }
    let what = match g.kind {
        Kind::Game if f.korri => "Korri game",
        Kind::Game => "Game",
        Kind::App | Kind::Android => "",
        Kind::Background | Kind::System => g.unit.as_deref().unwrap_or(""),
    };
    let count = g.pids.len();
    let text = match (what, count) {
        ("", 0 | 1) => String::new(),
        ("", n) => format!("{n} processes"),
        (what, 0 | 1) => what.into(),
        (what, n) => format!("{what}, {n} processes"),
    };
    ("", text, None)
}
/// The one row that stands for Android's own processes.
pub const ANDROID_SYSTEM: &str = "android:system";
/// Android processes without a launcher entry come from the sampler as groups
/// named by their raw process name (`.adservices`, `android.process.acore`).
/// They are not apps: fold them into one "Android system" row, as the
/// mock-up shows. The row has no action targets, so it offers Details only.
pub fn fold_android(s: &mut Sample) {
    let raw = |g: &Group| {
        g.kind == Kind::Android && g.icon.is_none() && g.app_id.as_deref() == Some(g.name.as_str())
    };
    if !s.groups.iter().any(raw) {
        return;
    }
    let (folded, mut kept): (Vec<_>, Vec<_>) =
        std::mem::take(&mut s.groups).into_iter().partition(raw);
    let usage = totals(&folded).overall;
    let cpu: HashMap<Pid, f32> = s.procs.iter().map(|p| (p.pid, p.cpu)).collect();
    let mut pids: Vec<Pid> = folded.iter().flat_map(|g| g.pids.iter().copied()).collect();
    pids.sort_by(|a, b| {
        let of = |p| cpu.get(p).copied().unwrap_or_default();
        of(b).total_cmp(&of(a)).then(a.cmp(b))
    });
    let user = &folded[0].user;
    kept.push(Group {
        id: ANDROID_SYSTEM.into(),
        kind: Kind::Android,
        name: "Android system".into(),
        app_id: None,
        icon: None,
        shared: false,
        share_key: folded[0].share_key,
        pids,
        targets: vec![],
        manager: Manager::System,
        unit: None,
        user: if folded.iter().all(|g| &g.user == user) {
            user.clone()
        } else {
            String::new()
        },
        cpu: usage.cpu,
        mem: usage.mem,
        gpu: usage.gpu,
        battery_est: usage.battery_est,
        facts: Facts::default(),
    });
    s.groups = kept;
}
#[derive(Clone, Debug)]
pub enum Row {
    Summary,
    Header,
    Label(String, Values),
    /// A filter result island's name and how many rows it found.
    Found(&'static str, usize),
    /// The row, its depth in the tree, and whether it is its parent's last child.
    Task(Key, usize, bool),
    More(usize, usize),
    Empty(&'static str),
    Skeleton,
    Footer,
}
#[derive(Clone, Debug)]
pub struct Line {
    pub key: Key,
    pub name: String,
    pub user: String,
    pub state: String,
    pub fact: String,
    pub sign: Option<Sign>,
    /// A resting state (Sleeping, Idle) reads quietly in the State column.
    pub rest: bool,
    pub pid: Pid,
    pub threads: u32,
    pub v: Values,
    pub section: usize,
    pub index: usize,
}
impl Line {
    pub fn text(&self, c: Col) -> String {
        match c {
            Col::State => self.state.clone(),
            Col::User => self.user.clone(),
            Col::Threads => self.threads.to_string(),
            Col::Pid => self.pid.to_string(),
            _ => self.v.text(c),
        }
    }
    fn group(i: usize, g: &Group, api: bool) -> Self {
        let (state, fact, sign) = fact(g, api);
        Self {
            key: Key::Group(g.id.clone()),
            name: g.name.clone(),
            user: g.user.clone(),
            state: state.into(),
            fact,
            sign,
            rest: false,
            pid: g.pids.first().copied().unwrap_or_default(),
            threads: 0,
            v: Values {
                cpu: g.cpu,
                mem: g.mem,
                gpu: g.gpu,
                battery: g.battery_est,
            },
            section: match g.kind {
                Kind::App | Kind::Game => 0,
                Kind::Android => 1,
                Kind::Background => 2,
                Kind::System => 3,
            },
            index: i,
        }
    }
    fn process(i: usize, p: &Proc) -> Self {
        let state = match p.state {
            'R' => "Running",
            'Z' => "Zombie",
            'S' => "Sleeping",
            'I' => "Idle",
            'T' | 't' => "Stopped",
            'D' => "Waiting",
            _ => "Other",
        };
        Self {
            key: Key::Process(p.pid),
            name: p.name.clone(),
            user: p.user.clone(),
            state: state.into(),
            sign: None,
            rest: matches!(p.state, 'S' | 'I'),
            fact: format!(
                "pid {}, {}, {} thread{}",
                p.pid,
                p.user,
                p.threads,
                if p.threads == 1 { "" } else { "s" }
            ),
            pid: p.pid,
            threads: p.threads,
            v: Values {
                cpu: p.cpu,
                mem: p.rss,
                gpu: p.gpu,
                battery: None,
            },
            section: 4,
            index: i,
        }
    }
}
pub struct Model {
    pub settings: Settings,
    pub peak: f32,
    pub sample: Option<Sample>,
    pub lines: HashMap<Key, Line>,
    pub rows: Vec<Row>,
    pub targets: Vec<Key>,
    pub tab: Tab,
    pub sort: Col,
    pub ascending: bool,
    pub tree: bool,
    pub others: bool,
    pub idle: bool,
    pub query: String,
    pub expanded: [bool; 4],
    pub selected: Option<Key>,
    pub marked: HashSet<Key>,
    pub closing: HashMap<Key, Instant>,
    pub history: HashMap<Key, VecDeque<f32>>,
    pub cpu: VecDeque<f32>,
    pub mem: VecDeque<f32>,
    pub gpu: VecDeque<f32>,
    pub uid: u32,
    pub scope: Option<GroupId>,
    pub open: usize,
    pub phone: Usage,
    sections: [Usage; 4],
    pub top_app: Option<Key>,
    order: Vec<Key>,
    last_sort: Option<Instant>,
    pub touched: Option<Instant>,
}
impl Model {
    pub fn new(uid: u32) -> Self {
        Self {
            settings: Settings::default(),
            peak: 0.,
            sample: None,
            lines: HashMap::new(),
            rows: vec![Row::Skeleton; 6],
            targets: vec![],
            tab: Tab::Apps,
            sort: Col::Cpu,
            ascending: false,
            tree: true,
            others: true,
            idle: true,
            query: String::new(),
            expanded: [false; 4],
            selected: None,
            marked: HashSet::new(),
            closing: HashMap::new(),
            history: HashMap::new(),
            cpu: VecDeque::new(),
            mem: VecDeque::new(),
            gpu: VecDeque::new(),
            uid,
            scope: None,
            open: 0,
            phone: Usage::default(),
            sections: Default::default(),
            top_app: None,
            order: vec![],
            last_sort: None,
            touched: None,
        }
    }
    pub fn group(&self, key: &Key) -> Option<&Group> {
        let Key::Group(_) = key else { return None };
        self.sample.as_ref()?.groups.get(self.lines.get(key)?.index)
    }
    pub fn proc(&self, pid: Pid) -> Option<&Proc> {
        self.sample
            .as_ref()?
            .procs
            .get(self.lines.get(&Key::Process(pid))?.index)
    }
    /// Capture the exact targets, never a row key that would be resolved later.
    pub fn action(&self, key: &Key, force: bool) -> Option<Action> {
        match key {
            Key::Process(pid) if *pid > 1 => Some(Action::Signal(
                self.proc(*pid)?.target(),
                if force { Signal::Kill } else { Signal::Term },
            )),
            Key::Process(_) => None,
            Key::Group(_) => self.group(key)?.action(force),
        }
    }
    pub fn needs_auth(&self, key: &Key) -> bool {
        match key {
            Key::Process(pid) => self.proc(*pid).is_none_or(|p| p.uid != self.uid),
            Key::Group(_) => self
                .action(key, true)
                .is_none_or(|a| a.needs_auth(self.uid)),
        }
    }
    pub fn force_due(&self, k: &Key, now: Instant) -> bool {
        self.closing.get(k).is_some_and(|start| {
            now.saturating_duration_since(*start)
                >= Duration::from_millis(self.settings.grace.into())
        })
    }
    pub fn update(&mut self, mut s: Sample) {
        fold_android(&mut s);
        let now = s.at;
        let api = s.denial != DenialState::Unavailable;
        self.lines.clear();
        self.open = 0;
        let usage = denial_procs::totals(&s.groups);
        self.phone = usage.overall;
        let kind = |k| usage.by_kind.get(&k).copied().unwrap_or_default();
        // Games and ordinary apps share one header. A shared process must
        // count once even if its windows are classified differently.
        let open = match (
            usage.by_kind.get(&Kind::Game),
            usage.by_kind.get(&Kind::App),
        ) {
            (Some(_), Some(_)) => {
                let apps: Vec<_> = s
                    .groups
                    .iter()
                    .filter(|g| matches!(g.kind, Kind::Game | Kind::App))
                    .cloned()
                    .collect();
                denial_procs::totals(&apps).overall
            }
            (Some(g), _) => *g,
            _ => kind(Kind::App),
        };
        self.sections = [
            open,
            kind(Kind::Android),
            kind(Kind::Background),
            kind(Kind::System),
        ];
        for (i, g) in s.groups.iter().enumerate() {
            let l = Line::group(i, g, api);
            self.open += usize::from(l.section == 0);
            self.lines.insert(l.key.clone(), l);
        }
        for (i, p) in s.procs.iter().enumerate() {
            let l = Line::process(i, p);
            self.lines.insert(l.key.clone(), l);
        }
        self.closing.retain(|k, _| self.lines.contains_key(k));
        self.marked.retain(|k| self.lines.contains_key(k));
        self.history.retain(|k, _| self.lines.contains_key(k));
        for (k, l) in &self.lines {
            push(
                self.history.entry(k.clone()).or_default(),
                l.v.cpu,
                self.settings.history(),
            );
        }
        push(&mut self.cpu, s.system.cpu, self.settings.history());
        push(
            &mut self.mem,
            self.phone.mem as f32 / s.system.mem_total.max(1) as f32,
            self.settings.history(),
        );
        push(
            &mut self.gpu,
            s.system.gpu.unwrap_or_default(),
            self.settings.history(),
        );
        self.sample = Some(s);
        let due = self.last_sort.is_none_or(|a| {
            now.saturating_duration_since(a) >= Duration::from_millis(self.settings.resort.into())
        }) && self.touched.is_none_or(|a| {
            now.saturating_duration_since(a) >= Duration::from_millis(self.settings.hold.into())
        });
        self.rebuild(due);
    }
    fn ordered(&self, sort: bool) -> Vec<&Line> {
        let mut items: Vec<_> = self.lines.values().collect();
        let rank: HashMap<_, _> = self.order.iter().enumerate().map(|(i, k)| (k, i)).collect();
        items.sort_by(|a, b| {
            if !sort {
                return rank
                    .get(&a.key)
                    .unwrap_or(&usize::MAX)
                    .cmp(rank.get(&b.key).unwrap_or(&usize::MAX));
            }
            let cmp = match self.sort {
                Col::Cpu => a.v.cpu.total_cmp(&b.v.cpu),
                Col::Memory => a.v.mem.cmp(&b.v.mem),
                Col::Gpu => {
                    a.v.gpu
                        .partial_cmp(&b.v.gpu)
                        .unwrap_or(std::cmp::Ordering::Equal)
                }
                Col::Battery => {
                    a.v.battery
                        .partial_cmp(&b.v.battery)
                        .unwrap_or(std::cmp::Ordering::Equal)
                }
                Col::Pid => a.pid.cmp(&b.pid),
                Col::Threads => a.threads.cmp(&b.threads),
                Col::User => b.user.cmp(&a.user),
                Col::State => b.state.cmp(&a.state),
            };
            (if self.ascending { cmp } else { cmp.reverse() })
                .then_with(|| a.name.cmp(&b.name))
                .then(a.pid.cmp(&b.pid))
        });
        items
    }
    pub fn rebuild(&mut self, sort: bool) {
        let Some(s) = &self.sample else { return };
        if sort {
            self.last_sort = Some(s.at);
        }
        let items = self.ordered(sort);
        let order = items.iter().map(|l| l.key.clone()).collect();
        let q = self.query.trim().to_lowercase();
        let filter = !q.is_empty();
        let mut sections: [Vec<&Line>; 5] = Default::default();
        let scope = self
            .scope
            .as_ref()
            .and_then(|id| self.group(&Key::Group(id.clone())));
        for l in items {
            let p = self.proc(l.pid);
            if filter
                && !l.name.to_lowercase().contains(&q)
                && !l.fact.to_lowercase().contains(&q)
                && !l.user.to_lowercase().contains(&q)
                && !p.is_some_and(|p| p.cmdline.iter().any(|a| a.to_lowercase().contains(&q)))
            {
                continue;
            }
            if l.section == 4
                && ((!self.others && self.needs_auth(&l.key))
                    || (!self.idle && l.v.cpu == 0.)
                    || scope.is_some_and(|g| !g.pids.contains(&l.pid)))
            {
                continue;
            }
            sections[if filter && l.section < 4 {
                0
            } else {
                l.section
            }]
            .push(l);
        }
        let mut rows = vec![];
        if !filter {
            rows.extend([Row::Summary, Row::Header]);
        }
        if filter || self.tab == Tab::Apps {
            for (i, label) in ["Open apps", "Android", "Background", "System"]
                .iter()
                .enumerate()
            {
                let group = &sections[i];
                if group.is_empty() {
                    if i == 0 && !filter {
                        rows.push(Row::Empty("No apps are open"));
                    }
                    continue;
                }
                // A search label names what was found and counts it.
                rows.push(if filter {
                    Row::Found("Apps", group.len())
                } else {
                    Row::Label(label.to_string(), self.sections[i].into())
                });
                // Closed only above four rows: "Show 1 more" would cost the
                // row it saves.
                let n = if i >= 2 && !self.expanded[i] && group.len() > 4 {
                    3
                } else {
                    group.len()
                };
                rows.extend(
                    group
                        .iter()
                        .take(n)
                        .map(|l| Row::Task(l.key.clone(), 0, false)),
                );
                if group.len() > n {
                    rows.push(Row::More(i, group.len() - n))
                }
            }
        }
        if filter || self.tab == Tab::Processes {
            let list = &sections[4];
            if filter && !list.is_empty() {
                rows.push(Row::Found("Processes", list.len()));
            }
            if self.tree && !filter {
                rows.extend(tree(list, s, sort, &self.targets));
            } else {
                rows.extend(list.iter().map(|l| Row::Task(l.key.clone(), 0, false)));
            }
        }
        self.top_app = sections[0].first().map(|l| l.key.clone());
        self.order = order;
        self.targets = rows
            .iter()
            .filter_map(|r| {
                if let Row::Task(k, ..) = r {
                    Some(k.clone())
                } else {
                    None
                }
            })
            .collect();
        if self.targets.is_empty() && !rows.iter().any(|r| matches!(r, Row::Empty(_))) {
            rows.push(Row::Empty(if filter {
                "No matches"
            } else {
                "No processes"
            }));
        }
        if !filter {
            rows.push(Row::Footer);
        }
        if self
            .selected
            .as_ref()
            .is_none_or(|k| !self.targets.contains(k))
        {
            self.selected = self.targets.first().cloned()
        }
        self.peak = self
            .targets
            .iter()
            .filter_map(|k| self.lines[k].v.share(self.sort, s.system.mem_total))
            .fold(0., f32::max);
        self.rows = rows;
    }
}
fn push(h: &mut VecDeque<f32>, x: f32, limit: usize) {
    while h.len() >= limit {
        h.pop_front();
    }
    h.push_back(x);
}
// Iterative post-order: a long parent chain must not overflow the stack. A
// missing parent, or a cycle during a /proc read, must not hide a process.
fn tree(list: &[&Line], s: &Sample, sort: bool, old: &[Key]) -> Vec<Row> {
    let mut kids: HashMap<Pid, Vec<Pid>> = HashMap::new();
    let mut total: HashMap<_, _> = list.iter().map(|l| (l.pid, l.v.cpu)).collect();
    let mut roots = vec![];
    for l in list {
        let parent = s.procs[l.index].ppid;
        if total.contains_key(&parent) {
            kids.entry(parent).or_default().push(l.pid);
        } else {
            roots.push(l.pid)
        }
    }
    let mut seen = HashSet::new();
    let mut stack = roots.clone();
    let mut walk = vec![];
    while let Some(p) = stack.pop() {
        if seen.insert(p) {
            walk.push(p);
            stack.extend(kids.get(&p).into_iter().flatten());
        }
    }
    for &p in walk.iter().rev() {
        if let Some(k) = kids.get(&p) {
            let sum: f32 = k.iter().map(|c| total[c]).sum();
            *total.get_mut(&p).unwrap() += sum;
        }
    }
    let rank: HashMap<_, _> = old.iter().enumerate().map(|(i, k)| (k, i)).collect();
    for group in kids.values_mut().chain(std::iter::once(&mut roots)) {
        group.sort_by(|a, b| {
            if sort {
                total[b].total_cmp(&total[a])
            } else {
                let pos = |p| rank.get(&Key::Process(p)).copied().unwrap_or(usize::MAX);
                pos(*a).cmp(&pos(*b))
            }
        });
    }
    let mut stack: Vec<_> = roots.into_iter().rev().map(|p| (p, 0, false)).collect();
    let mut rows = vec![];
    while let Some((p, d, last)) = stack.pop() {
        rows.push(Row::Task(Key::Process(p), d, last));
        if let Some(k) = kids.get(&p) {
            stack.extend(
                k.iter()
                    .enumerate()
                    .rev()
                    .map(|(i, &c)| (c, d + 1, i + 1 == k.len())),
            );
        }
    }
    rows.extend(
        list.iter()
            .filter(|l| !seen.contains(&l.pid))
            .map(|l| Row::Task(l.key.clone(), 0, false)),
    );
    rows
}
#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;

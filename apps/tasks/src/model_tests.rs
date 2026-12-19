use super::*;
use denial_procs::fake::FakeSource;
fn sample() -> Sample {
    FakeSource::default().sample().unwrap()
}
#[test]
fn ordering_and_grace() {
    let mut s = sample();
    let mut m = Model::new(1000);
    m.update(s.clone());
    let hades = m.targets[0].clone();
    assert!(m.needs_auth(&hades));
    let at = s.at;
    m.closing.insert(hades.clone(), at);
    s.groups[1].cpu = 0.9;
    for i in 1..=5 {
        s.at = at + Duration::from_secs(i);
        if i == 2 {
            m.touched = Some(s.at);
        }
        m.update(s.clone());
        assert_eq!(m.targets[0] == hades, i < 4);
        assert_eq!(m.force_due(&hades, s.at), i >= 5);
    }
}
#[test]
fn fact_priority_and_api() {
    let mut s = sample();
    let g = &mut s.groups[0];
    g.facts.paused = true;
    g.facts.keeps_awake = Some("sound".into());
    assert_eq!(fact(g, true).0, "CPU floor");
    g.facts.game_floor = None;
    assert_eq!(fact(g, true).1, "Paused, still using CPU");
    g.cpu = 0.01;
    assert_eq!(fact(g, true).1, "Paused in background");
    assert_eq!(fact(g, false).0, "");
    // Sound keeps the system awake, not the screen on.
    g.facts.paused = false;
    assert_eq!(fact(g, true).1, "Keeps the phone awake");
    g.facts.keeps_awake = Some("wayland".into());
    assert_eq!(fact(g, true).0, "Screen on");
}
#[test]
fn subtree_and_cycle() {
    let mut s = sample();
    s.procs = [
        (1, 0, 0.),
        (2, 1, 0.),
        (3, 1, 0.2),
        (4, 2, 0.3),
        (5, 6, 0.),
        (6, 5, 0.),
    ]
    .map(|(pid, ppid, cpu)| Proc {
        pid,
        ppid,
        cpu,
        ..Default::default()
    })
    .to_vec();
    let mut m = Model::new(1000);
    m.tab = Tab::Processes;
    m.update(s);
    assert_eq!(m.targets.len(), 6);
    assert_eq!(m.targets[..4], [1, 2, 4, 3].map(Key::Process));
}
#[test]
fn query_and_states() {
    let mut m = Model::new(1000);
    assert!(matches!(m.rows[0], Row::Skeleton));
    let mut s = sample();
    m.query = "telegram".into();
    m.update(s.clone());
    assert!(m.targets.iter().any(|k| matches!(k, Key::Group(_))));
    assert!(m.targets.iter().any(|k| matches!(k, Key::Process(_))));
    s.groups.clear();
    m.query.clear();
    m.update(s);
    assert!(
        m.rows
            .iter()
            .any(|r| matches!(r, Row::Empty("No apps are open")))
    );
}
#[test]
fn confirmation_keeps_identities_and_warns_for_nonleader() {
    let mut s = sample();
    let mut m = Model::new(1000);
    let g = s.groups.iter_mut().find(|g| g.kind == Kind::App).unwrap();
    let key = Key::Group(g.id.clone());
    let leader = Target {
        pid: 900,
        start_time: 10,
        uid: 1000,
    };
    let other = Target {
        pid: 901,
        start_time: 11,
        uid: 1001,
    };
    g.unit = None;
    g.targets = vec![leader, other];
    m.update(s.clone());
    let confirmed = m.action(&key, true).unwrap();
    assert!(confirmed.needs_auth(m.uid));
    assert!(m.needs_auth(&key));
    let g = s.groups.iter_mut().find(|g| g.kind == Kind::App).unwrap();
    g.targets[0].start_time += 1;
    g.targets.pop();
    m.update(s);
    assert_eq!(confirmed.targets(), &[leader, other]);
    assert_ne!(m.action(&key, true), Some(confirmed));
    assert!(!m.needs_auth(&key));
}
#[test]
fn signal_captures_start_even_if_pid_is_reused() {
    let mut s = sample();
    let mut m = Model::new(1000);
    let t = s.procs.iter().find(|p| p.pid > 1).unwrap().target();
    let k = Key::Process(t.pid);
    m.update(s.clone());
    let a = m.action(&k, false).unwrap();
    s.procs
        .iter_mut()
        .find(|p| p.pid == t.pid)
        .unwrap()
        .start_time += 1;
    m.update(s);
    assert_eq!(a, Action::Signal(t, Signal::Term));
    assert_ne!(m.action(&k, false), Some(a));
}
#[test]
fn shared_windows_count_once_in_open_apps_and_phone() {
    let mut s = sample();
    let mut a = s.groups[0].clone();
    a.kind = Kind::App;
    a.cpu = 0.2;
    a.mem = 1234;
    a.gpu = Some(0.4);
    a.battery_est = Some(0.125);
    let mut b = a.clone();
    b.id = "other window".into();
    b.kind = Kind::Game;
    s.groups = vec![a, b];
    let mut m = Model::new(1000);
    m.update(s);
    assert_eq!(m.phone.cpu, 0.2);
    assert_eq!(m.phone.mem, 1234);
    let v = m
        .rows
        .iter()
        .find_map(|row| match row {
            Row::Label(label, v) if label == "Open apps" => Some(v),
            _ => None,
        })
        .unwrap();
    assert_eq!(v.cpu, 0.2);
    assert_eq!(v.mem, 1234);
    assert_eq!(v.gpu, Some(0.4));
    assert_eq!(v.battery, Some(0.25));
}
#[test]
fn second_line_never_repeats_the_island() {
    let s = sample();
    let line = |name: &str| fact(s.groups.iter().find(|g| g.name == name).unwrap(), false).1;
    assert_eq!(line("Hades"), "Korri game, 17 processes");
    assert_eq!(line("Forgerie"), "12 processes");
    assert_eq!(line("Signal"), "2 processes");
    assert_eq!(line("Maps"), "");
    assert_eq!(line("Korri"), "korrid.service, 8 processes");
    assert_eq!(line("Denial"), "2 processes");
    assert_eq!(line("systemd"), "");
}
#[test]
fn open_android_apps_sit_with_open_apps() {
    let mut s = sample();
    let telegram = s.groups.iter_mut().find(|g| g.name == "Telegram").unwrap();
    telegram.window = None;
    let mut m = Model::new(1000);
    m.update(s);
    let section = |name: &str| {
        m.lines
            .values()
            .find(|l| l.name == name && matches!(l.key, Key::Group(_)))
            .unwrap()
            .section
    };
    assert_eq!(section("Teams"), 0);
    assert_eq!(section("Telegram"), 1);
    assert_eq!(section("Android system"), 1);
    let label = |name: &str| {
        m.rows.iter().find_map(|r| match r {
            Row::Label(l, v) if l == name => Some(v.mem),
            _ => None,
        })
    };
    // Android's island counts Telegram and Android system only.
    let android = m.sample.as_ref().unwrap().groups.iter();
    let expected: u64 = android
        .filter(|g| matches!(g.name.as_str(), "Telegram" | "Android system"))
        .map(|g| g.mem)
        .sum();
    assert_eq!(label("Android"), Some(expected));
}
#[test]
fn sections_close_only_above_four_rows() {
    let mut m = Model::new(1000);
    let mut s = sample();
    let mut fifth = s
        .groups
        .iter()
        .find(|g| g.name == "systemd")
        .unwrap()
        .clone();
    fifth.id = "unit:/system.slice/fifth.service".into();
    fifth.name = "Fifth".into();
    fifth.share_key.pid = 7;
    s.groups.push(fifth);
    m.update(s);
    // The fake has four Background groups; with this one five System.
    let more: Vec<_> = m
        .rows
        .iter()
        .filter_map(|r| match r {
            Row::More(section, n) => Some((*section, *n)),
            _ => None,
        })
        .collect();
    assert_eq!(more, [(3, 2)]);
}
#[test]
fn estimates_and_totals_read_as_the_mock_up() {
    assert_eq!(estimate(Some(0.004)), "<1%");
    assert_eq!(estimate(Some(0.306)), "31%");
    assert_eq!(estimate(None), "–");
    let v = Values {
        cpu: 0.,
        mem: 0,
        gpu: None,
        battery: Some(0.352),
    };
    assert_eq!(v.total(Col::Gpu, true), "");
    assert_eq!(v.total(Col::Battery, true), "about 35%");
    assert_eq!(v.total(Col::Battery, false), "35%");
    assert!(v.quiet(Col::Cpu) && v.quiet(Col::Gpu) && !v.quiet(Col::Battery));
}
#[test]
fn rows_that_share_a_name_say_which_window() {
    let mut s = sample();
    let forgerie = s
        .groups
        .iter()
        .find(|g| g.name == "Forgerie")
        .unwrap()
        .clone();
    // asama: two Chromium web apps of pid 8406, two Markup processes whose
    // windows are both titled "Markup" (windows.get, 2026-12-17).
    let window = |id: &str, title: &str| OpenWindow {
        id: id.into(),
        title: Some(title.into()),
    };
    let mut rows = vec![];
    for (id, name, title, paused) in [
        ("11", "Chromium", "Forgerie", true),
        (
            "31",
            "Chromium",
            "My New Favorite Skill Is Effortless - YouTube",
            true,
        ),
        ("30", "Markup", "Markup", false),
        ("25", "Markup", "Markup", true),
    ] {
        let mut g = forgerie.clone();
        g.id = format!("window:{id}");
        g.name = name.into();
        g.window = Some(window(id, title));
        g.facts.paused = paused;
        g.cpu = 0.;
        rows.push(g);
    }
    s.groups = rows;
    let mut m = Model::new(1000);
    m.update(s);
    let fact = |id: &str| m.lines[&Key::Group(format!("window:{id}"))].fact.clone();
    assert_eq!(fact("11"), "Forgerie, paused in background");
    assert_eq!(
        fact("31"),
        "My New Favorite Skill Is Effortless - YouTube, paused in background"
    );
    assert_eq!(fact("25"), "Window 1, paused in background");
    assert_eq!(fact("30"), "Window 2");
    // A table without second lines shows the teller beside the name.
    let teller = |id: &str| m.lines[&Key::Group(format!("window:{id}"))].teller.clone();
    assert_eq!(teller("11").as_deref(), Some("Forgerie"));
    assert_eq!(teller("25").as_deref(), Some("Window 1"));
    // A name that only one row has keeps its usual line.
    let one = sample();
    let tellers = tellers(&one.groups);
    assert!(tellers.is_empty());
}
#[test]
fn own_row_says_this_app_and_never_force_closes() {
    let mut s = sample();
    let mut m = Model::new(1000);
    let g = s.groups.iter_mut().find(|g| g.name == "Forgerie").unwrap();
    m.me = g.pids[0];
    g.facts.paused = true;
    let key = Key::Group(g.id.clone());
    m.update(s.clone());
    assert_eq!(m.lines[&key].fact, "This app");
    assert_eq!(m.lines[&key].teller.as_deref(), Some("This app"));
    assert!(m.is_me(&key) && m.is_me(&Key::Process(m.me)));
    assert!(matches!(m.action(&key, false), Some(Action::Close(_))));
    assert_eq!(m.action(&key, true), None);
    assert_eq!(m.action(&Key::Process(m.me), true), None);
    assert!(!m.needs_auth(&key));
    // A close that has not ended it in time never turns into Force close.
    m.closing.insert(key.clone(), s.at);
    s.at += Duration::from_secs(60);
    m.update(s);
    assert!(!m.force_due(&key, m.sample.as_ref().unwrap().at));
}
#[test]
fn detail_processes_rank_by_the_measure() {
    let mut s = sample();
    let g = s
        .groups
        .iter()
        .find(|g| g.name == "Forgerie")
        .unwrap()
        .clone();
    let key = Key::Group(g.id.clone());
    // The leader comes first in Group::pids but is not the busiest.
    for (i, p) in s
        .procs
        .iter_mut()
        .filter(|p| g.pids.contains(&p.pid))
        .enumerate()
    {
        p.cpu = if i == 3 { 0.5 } else { 0.01 };
        p.rss = if i == 5 { 9_000_000_000 } else { 1_000 };
        p.gpu = (i == 7).then_some(0.3);
    }
    let mut m = Model::new(1000);
    m.update(s);
    let first = |c| m.members(&key, c)[0].pid;
    assert_eq!(first(Col::Cpu), g.pids[3]);
    assert_eq!(first(Col::Memory), g.pids[5]);
    assert_eq!(first(Col::Gpu), g.pids[7]);
    assert_eq!(first(Col::Battery), g.pids[3]);
    assert_eq!(m.members(&key, Col::Cpu).len(), g.pids.len());
}

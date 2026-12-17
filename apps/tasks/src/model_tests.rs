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
    g.facts.keeps_awake = Some("media".into());
    assert_eq!(fact(g, true).0, "CPU floor");
    g.facts.game_floor = None;
    assert_eq!(fact(g, true).1, "Paused, still using CPU");
    g.cpu = 0.01;
    assert_eq!(fact(g, true).1, "Paused in background");
    assert_eq!(fact(g, false).0, "");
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
            .any(|r| matches!(r, Row::Empty("No apps open")))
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

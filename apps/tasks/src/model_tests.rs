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

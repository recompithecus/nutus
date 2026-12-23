use super::*;
#[test]
fn two_windows_one_pid() {
    let windows=serde_json::from_str(r#"{"windows":[{"pid":21172,"id":"1","app_id":"chromium","paused":true},{"pid":21172,"id":"2","app_id":"chromium"}]}"#).unwrap();
    let ps = [Proc {
        pid: 21172,
        cpu: 0.125,
        rss: 368028 * 1024,
        gpu: Some(0.25),
        uid: 1000,
        start_time: 42,
        name: "chromium".into(),
        ..Default::default()
    }];
    let groups = groups::collect(&ps, |_| "/", &windows, &Default::default(), false);
    assert_eq!(groups.len(), 2);
    assert!(
        groups
            .iter()
            .all(|g| g.shared && g.share_key == ps[0].target())
    );
    let counted = totals(&groups);
    assert_eq!(
        counted.overall,
        Usage {
            cpu: ps[0].cpu,
            mem: ps[0].rss,
            gpu: ps[0].gpu,
            battery_est: None
        }
    );
    assert_eq!(counted.by_kind[&Kind::App], counted.overall);
    let mut reused = groups.clone();
    reused[1].share_key.start_time += 1;
    assert_eq!(totals(&reused).overall.mem, 2 * ps[0].rss);
    assert_ne!(groups[0].id, groups[1].id);
    assert_ne!(groups[0].facts.paused, groups[1].facts.paused);
}
fn process(pid: Pid, ppid: Pid, uid: u32, name: &str) -> Proc {
    Proc {
        pid,
        ppid,
        uid,
        name: name.into(),
        start_time: pid.into(),
        cmdline: vec![name.into()],
        ..Default::default()
    }
}
#[test]
fn force_close_stays_within_the_application() {
    let ps = [
        process(21172, 1980, 1000, "chromium"),
        process(21191, 21172, 1000, "chromium"),
        process(21283, 21172, 1001, "helper"),
        process(1980, 21172, 1000, "deniald"),
        process(902991, 21172, 1000, "sway"),
        process(1445, 21172, 1000, "syncthing"),
        process(3333, 21283, 1000, "grandchild"),
    ];
    let w = serde_json::from_str(r#"{"windows":[{"id":"1","pid":21172}]}"#).unwrap();
    let gs = groups::collect(
        &ps,
        |pid| {
            if pid == 1445 {
                "/system.slice/syncthing.service"
            } else {
                "/"
            }
        },
        &w,
        &Default::default(),
        false,
    );
    let g = gs.iter().find(|g| g.kind == Kind::App).unwrap();
    assert_eq!(
        g.action(true),
        Some(Action::ForceClose(vec![ps[0].target(), ps[1].target()]))
    );
    assert_eq!(g.action(false), Some(Action::Close(ps[0].target())));
    assert!(
        !gs.iter()
            .flat_map(|g| &g.targets)
            .any(|t| [1980, 902991].contains(&t.pid))
    );
}
#[test]
fn game_targets_only_the_game_unit() {
    let ps = [
        process(903941, 903816, 56774, "Hades.exe"),
        process(902991, 1, 56774, "sway"),
        process(903190, 1, 56774, "korri-steam-hos"),
        process(903191, 1, 56774, "korri-game-audio"),
    ];
    let path = |pid| match pid {
        903941 => "/korri.slice/korri-games.slice/korri-game-5631.service",
        902991 => "/system.slice/korri-compositor.service",
        903190 => "/korri.slice/korri-steam-host-5631.service",
        _ => "/korri.slice/korri-game-audio-5631.service",
    };
    let gs = groups::collect(&ps, path, &Default::default(), &Default::default(), false);
    let game = gs.iter().find(|g| g.kind == Kind::Game).unwrap();
    assert_eq!(game.pids.len(), 4);
    assert_eq!(game.targets, [ps[0].target()]);
    assert!(matches!(game.action(true), Some(Action::EndGame(_))));
}
#[test]
fn android_packages_are_not_window_children() {
    let ps = [
        process(824638, 824615, 0, "init"),
        process(824969, 824638, 0, "main"),
        process(826472, 824969, 10119, "com.microsoft.teams"),
    ];
    let w = serde_json::from_str(r#"{"windows":[{"pid":824638,"id":"1"}]}"#).unwrap();
    let mut catalog = desktop::Catalog::default();
    catalog.insert(
        "droidloom-com.microsoft.teams",
        "[Desktop Entry]\nName=Teams",
        &[],
    );
    let gs = groups::collect(
        &ps,
        |_| "/system.slice/droidloom.service",
        &w,
        &catalog,
        false,
    );
    let g = gs.iter().find(|g| g.name == "Teams").unwrap();
    assert_eq!(g.targets, [ps[2].target()]);
    let system = gs.iter().find(|g| g.name == "Android system").unwrap();
    assert!(system.action(true).is_none());
}
#[test]
fn service_carries_manager_and_all_owners() {
    let ps = [
        process(1390, 1, 1000, "syncthing"),
        process(1445, 1390, 1001, "syncthing"),
    ];
    let groups = groups::collect(
        &ps,
        |_| "/user.slice/user-1000.slice/user@1000.service/app.slice/syncthing.service",
        &Default::default(),
        &Default::default(),
        false,
    );
    let a = groups[0].action(true).unwrap();
    assert!(matches!(&a,Action::StopUnit(s) if s.manager==Manager::User(1000)));
    assert!(a.needs_auth(1000));
    assert_eq!(a.targets().len(), 2);
    let mixed = Action::ForceClose(vec![ps[0].target(), ps[1].target()]);
    assert!(mixed.needs_auth(1000));
}

#[test]
fn battery_history_labels_only_an_observed_unplug() {
    let mut source = ProcSource::new();
    let mut battery = Battery::default();
    let mut group = fake::FakeSource::default()
        .sample()
        .unwrap()
        .groups
        .remove(1);
    group.cpu = 0.5;
    group.gpu = None;
    let mut other = group.clone();
    other.id = "second-window".into();
    source.groups = vec![group, other];
    source.battery_shares(&mut battery, 1., 8);
    assert_eq!(battery.estimate_since, EstimateSince::TasksStarted);
    assert_eq!(source.groups[0].battery_est, Some(0.5));
    assert_eq!(totals(&source.groups).overall.battery_est, Some(1.0));
    battery.charging = true;
    source.battery_shares(&mut battery, 1., 8);
    battery.charging = false;
    source.battery_shares(&mut battery, 1., 8);
    assert_eq!(battery.estimate_since, EstimateSince::Unplugged);
    assert_eq!(source.groups[0].battery_est, None);
    source.groups.pop();
    source.battery_shares(&mut battery, 1., 8);
    assert_eq!(source.groups[0].battery_est, Some(1.));
}

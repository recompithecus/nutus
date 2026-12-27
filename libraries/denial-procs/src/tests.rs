use super::*;
use linux::*;
#[test]
fn parses_proc_fields() {
    let s=stat("903941 (Hades ) game) R 903816 0 0 0 0 0 0 0 0 0 203 12 0 0 20 -10 44 0 1001 9999 597112 0",4096).unwrap();
    assert_eq!(
        (s.p.ppid, s.p.nice, s.p.threads, s.start, s.ticks, s.p.rss),
        (903816, -10, 44, 1001, 215, 2388448 * 1024)
    );
    assert_eq!(s.p.name, "Hades ) game");
    assert!(stat("1 (x)", 4096).is_none());
    assert_eq!(uid("Name:\tmain\nUid:\t0 10055 10055 10055"), Some(10055));
    assert_eq!(args(b"game\0a b\0\0"), ["game", "a b", ""]);
    assert_eq!(
        cgroup("0::/korri.slice/x.service\n"),
        Some("/korri.slice/x.service")
    );
    assert_eq!(cgroup("1:name=systemd:/user.slice"), Some("/user.slice"));
}
#[test]
fn reads_gpu_engines() {
    assert_eq!(
        fdinfo(
            "drm-driver: msm\ndrm-client-id: 4\ndrm-engine-gpu: 53 ns\ndrm-engine-capacity-gpu: 2\ndrm-engine-render: 17 ns"
        ),
        Some((Some("msm:4".into()), 70))
    );
    assert!(fdinfo("pos: 0").is_none())
}
#[test]
fn reads_system() {
    let mut s = System::default();
    system::memory("MemTotal: 23201964 kB\nMemAvailable: 11660496 kB\nCached: 14848800 kB\nSwapTotal: 11600892 kB\nSwapFree: 11600700 kB",&mut s).unwrap();
    assert_eq!(s.mem_used, 11541468 * 1024);
    assert_eq!(s.swap_used, 192 * 1024);
    system::load("2.93 2.85 1.86 5/2788 907462", &mut s).unwrap();
    assert_eq!(s.threads, 2788);
    let mut m = system::Meters::default();
    m.cpu("cpu 10 0 0 50\ncpu6 2 0 0 5", &mut System::default())
        .unwrap();
    assert_eq!(
        m.cpu("cpu 20 0 0 75 5 0 0 0 5\ncpu6 4 0 0 7", &mut s)
            .unwrap(),
        40
    );
    assert_eq!(s.cpu, 0.25);
    assert_eq!(s.cores[0].load, 0.5)
}
#[test]
fn phone_tree() {
    let mut catalog = desktop::Catalog::default();
    catalog.insert(
        "droidloom-com.microsoft.teams",
        "[Desktop Entry]\nName=Teams",
        &[],
    );
    catalog.insert(
        "org.chromium.Chromium",
        "[Desktop Entry]\nName=Chromium\nExec=/bin/chromium %U",
        &[],
    );
    let windows=serde_json::from_str(r#"{"windows":[{"pid":21172,"id":"1","app_id":"chromium","paused":true},{"pid":902991,"id":"8"}],"idle_inhibitors":[{"pid":21172,"window":"1","why":"wayland","active":false}],"sleep_holds":[{"why":"sound","app":"com.microsoft.teams","pid":826472}],"game":{"window":"8","floors":[{"tid":902991,"util_min":615}]}}"#).unwrap();
    let ps = [
        (903941, 903816, "Hades.exe"),
        (902991, 1, "sway"),
        (21172, 1980, "chromium"),
        (21191, 21172, "chromium"),
        (21283, 21191, "chromium"),
        (1980, 1936, "deniald"),
        (824638, 824615, "init"),
        (824969, 824638, "main"),
        (826472, 824969, "microsoft.teams"),
        (1390, 1, "syncthing"),
        (1445, 1390, "syncthing"),
        (2, 0, "kthreadd"),
        (22, 2, "kworker"),
    ]
    .map(|(pid, ppid, name)| Proc {
        pid,
        ppid,
        name: name.into(),
        uid: if pid == 826472 { 10119 } else { 1000 },
        cmdline: vec![
            if pid == 826472 {
                "com.microsoft.teams"
            } else {
                name
            }
            .into(),
        ],
        ..Default::default()
    });
    let path = |pid| match pid {
        903941 => {
            "/korri.slice/korri-games.slice/korri-game-5631ec71191428399abcf4f75e27ae80.service"
        }
        902991 => "/system.slice/korri-compositor.service",
        1390 | 1445 => "/system.slice/syncthing.service",
        _ => "/",
    };
    let gs = groups::collect(&ps, path, &windows, &catalog, false);
    let find = |name: &str| gs.iter().find(|g| g.name == name).unwrap();
    assert_eq!(
        find("Hades").facts.game_floor.unwrap(),
        Floor {
            tid: 902991,
            util_min: 615
        }
    );
    assert_eq!(find("Hades").pids, [903941, 902991]);
    assert_eq!(find("Teams").facts.keeps_awake.as_deref(), Some("sound"));
    // A hidden window's inhibitor holds nothing.
    assert_eq!(find("Chromium").facts.keeps_awake, None);
    assert!(find("Chromium").facts.paused);
    assert_eq!(find("Chromium").pids.len(), 3);
    assert_eq!(find("Denial").kind, Kind::System);
    assert_eq!(find("Syncthing").pids.len(), 2);
    assert_eq!(find("Kernel threads").pids.len(), 2);
    let fallback = groups::collect(&ps, path, &Default::default(), &catalog, true);
    assert!(
        fallback
            .iter()
            .any(|g| g.name == "Chromium" && g.pids.len() == 3 && !g.facts.paused)
    );
}
#[test]
fn live_sample() {
    let s = ProcSource::new().sample().unwrap();
    assert!(s.procs.iter().any(|p| p.pid == std::process::id()));
    assert!(s.system.mem_total > 0);
    assert!(!s.system.cores.is_empty())
}
#[test]
#[ignore = "release sampling measurement on a real host"]
fn sampling_cost() {
    fn cpu_time() -> Duration {
        let mut ts = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: clock_gettime receives writable timespec storage.
        assert_eq!(
            unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) },
            0
        );
        Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32)
    }
    let mut source = ProcSource::new();
    let start = cpu_time();
    let n = source.sample().unwrap().procs.len();
    let warm = cpu_time();
    for _ in 0..90 {
        std::hint::black_box(source.sample().unwrap());
    }
    eprintln!(
        "{n} processes, cold {:?}, warm average {:?}",
        warm - start,
        (cpu_time() - warm) / 90
    );
}

#[test]
fn battery_from_current_and_charge() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    for (name, value) in [
        ("current_now", "-1000000"),
        ("voltage_now", "4200000"),
        ("charge_now", "1750000"),
        ("capacity", "45"),
        ("temp", "351"),
        ("status", "Discharging"),
    ] {
        std::fs::write(path.join(name), value).unwrap();
    }
    let b = system::battery(path).unwrap();
    assert_eq!(b.watts, Some(4.2));
    assert_eq!(b.time_left, Some(Duration::from_secs(6300)));
    assert_eq!(b.temp, Some(35.1));
    std::fs::write(path.join("status"), "Charging").unwrap();
    assert_eq!(system::battery(path).unwrap().time_left, None);
}

#[test]
fn actions_require_current_identity() {
    use std::process::Command;
    let mut child = Command::new("sleep").arg("10").spawn().unwrap();
    let pid = child.id();
    let mut source = ProcSource::new();
    source.sample().unwrap();
    let target = source
        .sample()
        .unwrap()
        .procs
        .iter()
        .find(|p| p.pid == pid)
        .unwrap()
        .target();
    let other = Target {
        uid: target.uid.wrapping_add(1),
        ..target
    };
    assert_eq!(
        source.run(Action::Signal(other, Signal::Term)).unwrap(),
        Outcome::NeedsAuth
    );
    let stale = Target {
        start_time: target.start_time + 1,
        ..target
    };
    assert!(
        matches!(source.run(Action::Signal(stale,Signal::Term)),Err(ActionError::Skipped(ids)) if ids==[pid])
    );
    assert!(matches!(
        source.run(Action::Nice(target, 20)),
        Err(ActionError::Invalid)
    ));
    assert_eq!(source.run(Action::Nice(target, 19)).unwrap(), Outcome::Done);
    assert_eq!(
        source.run(Action::Signal(target, Signal::Term)).unwrap(),
        Outcome::Done
    );
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGTERM));
}

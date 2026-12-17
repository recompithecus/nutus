//! A deterministic, read-only window for a headless Wayland capture.
use super::*;
pub(super) struct Preview {
    pub desk: bool,
    landscape: bool,
    scene: String,
}
impl Preview {
    pub fn parse() -> Option<Self> {
        let mut args = std::env::args().skip(1);
        if args.next()?.as_str() != "--shot" {
            return None;
        }
        let shape = args.next().unwrap_or_default();
        Some(Self {
            desk: shape == "desk",
            landscape: shape == "landscape",
            scene: args.next().unwrap_or_default(),
        })
    }
    pub fn size(&self) -> (f32, f32) {
        let (w, h) = if self.desk {
            (1440., 900.)
        } else if self.landscape {
            (1344., 608.)
        } else {
            (608., 1344.)
        };
        (
            w / (denial_look::APP_ZOOM * PREVIEW_SCALE),
            h / (denial_look::APP_ZOOM * PREVIEW_SCALE),
        )
    }
}
impl Tasks {
    pub(super) fn fixture(&mut self, cx: &mut Cx) {
        let scene = self.preview.as_ref().unwrap().scene.clone();
        if scene == "loading" {
            return;
        }
        self.m.uid = 1000;
        self.m.tab = match scene.as_str() {
            "processes" | "process" | "sorted" | "more-processes" | "keys-processes" => {
                Tab::Processes
            }
            "graphs" | "more-graphs" => Tab::Graphs,
            _ => Tab::Apps,
        };
        self.m.sort = match scene.as_str() {
            "memory" => Col::Memory,
            "gpu" | "android" => Col::Gpu,
            "battery" => Col::Battery,
            _ => Col::Cpu,
        };
        self.m.tree = scene != "sorted";
        let mut src = denial_procs::fake::FakeSource::new(7);
        for _ in 0..HISTORY {
            let mut s = src.sample().unwrap();
            match scene.as_str() {
                "empty" => s.groups.clear(),
                "offline" => s.denial = DenialState::Unavailable,
                "one" => s.groups.truncate(1),
                "noaccess" => {
                    for p in &mut s.procs {
                        if p.uid != self.m.uid {
                            p.cmdline.clear();
                            p.gpu = None;
                        }
                    }
                }
                // What the phone's sampler gives: no GPU share for Android,
                // whose processes the session user cannot read.
                "android" => {
                    for g in s.groups.iter_mut().filter(|g| g.kind == Kind::Android) {
                        g.gpu = None;
                    }
                }
                "twins" => twins(&mut s, &mut self.m.me),
                "stress" => {
                    s.groups[0].name = "A".repeat(160);
                    s.groups[0].mem = 999_000_000_000;
                    s.groups[1].name = "F".into();
                    s.groups[1].gpu = None;
                }
                _ => {}
            }
            self.m.update(s);
        }
        if scene == "filter" {
            self.field
                .update(cx, |f, cx| f.set_text("telegram".into(), cx));
        }
        let first = self.m.targets.first().cloned();
        if matches!(scene.as_str(), "detail" | "process" | "noaccess")
            && let Some(k) = first.clone()
        {
            self.open(k, cx);
        }
        if matches!(scene.as_str(), "confirm" | "noaccess")
            && let Some(k) = first.clone()
        {
            self.ask(k, false);
        }
        if scene == "closing" {
            // One close under way, one past its grace time.
            let now = Instant::now();
            let late = Duration::from_millis(u64::from(self.m.settings.grace) + 1000);
            for (k, since) in self.m.targets.iter().skip(1).zip([now - late, now]) {
                self.m.closing.insert(k.clone(), since);
            }
        }
        self.menu = match scene.as_str() {
            "tune" => Some(Menu::Tune),
            "offline" | "more" | "more-processes" | "more-graphs" => Some(Menu::More),
            "keys" | "keys-processes" => Some(Menu::Keys),
            "sort" => Some(Menu::Sort),
            "actions" => first.map(Menu::Actions),
            _ => None,
        };
        if scene == "swipe" {
            self.reveal = self.m.targets.get(1).cloned();
        }
        if scene == "notice" {
            self.notice = Some(Notice::error(
                denial_procs::ActionError::Auth(denial_procs::AuthFailure::NotSetuid).to_string(),
            ));
        }
    }
}
/// The open rows asama showed (windows.get, 2026-12-17): two Chromium web
/// apps of one process, two Markup windows titled alike, and Tasks itself.
fn twins(s: &mut denial_procs::Sample, me: &mut u32) {
    let Some(base) = s.groups.iter().position(|g| g.name == "Forgerie") else {
        return;
    };
    let template = s.groups.remove(base);
    for (id, name, title, pid) in [
        ("11", "Chromium", "Forgerie", template.pids[0]),
        (
            "31",
            "Chromium",
            "My New Favorite Skill Is Effortless - YouTube",
            template.pids[0],
        ),
        ("25", "Markup", "Markup", 15424),
        ("30", "Markup", "Markup", 20467),
        ("28", "Tasks", "Tasks", 19270),
    ] {
        let mut g = template.clone();
        g.id = format!("window:{id}");
        g.name = name.into();
        g.window = Some(denial_procs::OpenWindow {
            id: id.into(),
            title: Some(title.into()),
        });
        g.facts.paused = id != "28";
        g.shared = pid == template.pids[0];
        if !g.shared {
            g.pids = vec![pid];
            g.share_key.pid = pid;
            g.cpu = 0.002;
            g.mem = 140_000_000;
            g.gpu = None;
            g.battery_est = None;
        }
        s.groups.insert(base, g);
    }
    *me = 19270;
}

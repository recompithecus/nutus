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
            "processes" | "process" | "sorted" => Tab::Processes,
            "graphs" => Tab::Graphs,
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
                // What the phone's sampler gives: Android processes without
                // a launcher entry, named by their process, with no GPU share.
                "android" => {
                    let template = s.groups.iter().find(|g| g.name == "Maps").cloned();
                    for g in s.groups.iter_mut().filter(|g| g.kind == Kind::Android) {
                        g.gpu = None;
                    }
                    for (i, raw) in [
                        ".adservices",
                        "android.ext.services",
                        "android.process.acore",
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let mut g = template.clone().unwrap();
                        g.id = format!("android:10000:{raw}");
                        g.name = raw.into();
                        g.app_id = Some(raw.into());
                        g.share_key.pid = 70_000 + i as u32;
                        g.gpu = None;
                        g.cpu = 0.0004;
                        s.groups.push(g);
                    }
                }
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
            "offline" | "more" => Some(Menu::More),
            "keys" => Some(Menu::Keys),
            "sort" => Some(Menu::Sort),
            "actions" => first.map(Menu::Actions),
            _ => None,
        };
        if scene == "swipe" {
            self.reveal = self.m.targets.get(1).cloned();
        }
        if scene == "notice" {
            self.notice = Some(Notice::error("pkexec must be setuid root"));
        }
    }
}

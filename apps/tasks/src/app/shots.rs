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
            "processes" => Tab::Processes,
            "graphs" => Tab::Graphs,
            _ => Tab::Apps,
        };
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
        if matches!(scene.as_str(), "detail" | "confirm" | "noaccess") {
            let k = self.m.targets[0].clone();
            self.open(k.clone(), cx);
            if matches!(scene.as_str(), "confirm" | "noaccess") {
                self.ask(k, false);
            }
        }
        if scene == "tune" {
            self.menu = Some(Menu::Tune);
        }
        if scene == "offline" {
            self.menu = Some(Menu::More);
        }
    }
}

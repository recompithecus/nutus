//! A deterministic, read-only window for a headless Wayland capture. A
//! scene holds still for a shot; a `play-…` scene acts out one move for a
//! recording, on the same paths a finger or a sample takes.
use super::*;
use denial_procs::fake::FakeSource;
use gpui::TouchPhase;
pub(super) struct Preview {
    pub desk: bool,
    landscape: bool,
    scene: String,
    /// The samples a playing scene goes on with.
    source: FakeSource,
    /// The apps a playing scene has closed.
    closed: Vec<Key>,
    /// How many samples a playing scene has taken.
    beat: usize,
}
/// One act of a playing scene.
#[derive(Clone, Copy)]
enum Step {
    Tab(Tab),
    Sort(Col),
    Open,
    Close,
    /// A long press on a row.
    Lift,
    Dismiss,
    /// A swipe on the first app that a swipe closes, past the commit.
    Swipe,
    /// The swiped app's processes have gone.
    Exit,
    /// A sample, as the worker's.
    Tick,
    Confirm,
    Notice,
    Filter(&'static str),
    Menu(fn() -> Menu),
}
/// What a playing scene does, and how long after the step before: each
/// starts once the one before has come to rest.
fn script(play: &str) -> Vec<(u64, Step)> {
    use Step::*;
    match play {
        "tabs" => vec![
            (1500, Tab(super::Tab::Processes)),
            (1100, Tab(super::Tab::Graphs)),
            (1100, Tab(super::Tab::Apps)),
        ],
        "measure" => vec![
            (1500, Sort(Col::Memory)),
            (1300, Sort(Col::Gpu)),
            (1300, Sort(Col::Cpu)),
        ],
        "sheet" => vec![(1500, Open), (1500, Close)],
        "lift" => vec![(1500, Lift), (1500, Dismiss)],
        "swipe" => vec![(1500, Swipe), (1400, Exit)],
        "live" => vec![(1000, Tick); 12],
        "confirm" => vec![(1500, Confirm), (1500, Dismiss)],
        "notice" => vec![(1500, Notice)],
        "filter" => vec![
            (1500, Filter("t")),
            (500, Filter("te")),
            (500, Filter("tel")),
            (1200, Filter("")),
        ],
        "menu" => vec![(1500, Menu(|| super::Menu::More)), (1200, Dismiss)],
        "tune" => vec![(1500, Menu(|| super::Menu::Tune)), (1200, Dismiss)],
        // "launch": the window opens, and that is the move.
        _ => vec![],
    }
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
            source: FakeSource::new(7),
            closed: vec![],
            beat: 0,
        })
    }
    /// Whether the scene moves: a still shows every move at its end.
    pub fn plays(&self) -> bool {
        self.scene.starts_with("play-")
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
    pub(super) fn fixture(&mut self, window: &mut Window, cx: &mut Cx) {
        let scene = self.preview.as_ref().unwrap().scene.clone();
        if scene == "loading" {
            return;
        }
        if let Some(play) = scene.strip_prefix("play-") {
            self.play(script(play), window, cx);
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
        for _ in 0..HISTORY {
            let mut s = self.preview.as_mut().unwrap().source.sample().unwrap();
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
            self.take(s);
        }
        // What the samples moved is at rest when the window opens.
        self.moves.ghosts.clear();
        self.moves.shift = None;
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
impl Tasks {
    /// Acts a playing scene out, a step at a time.
    fn play(&mut self, steps: Vec<(u64, Step)>, window: &mut Window, cx: &mut Cx) {
        cx.spawn_in(window, async move |this, cx| {
            for (wait, step) in steps {
                cx.background_executor()
                    .timer(Duration::from_millis(wait))
                    .await;
                if matches!(step, Step::Swipe) {
                    // The finger crosses 78% of the row in 28 frames, easing out.
                    for frame in 0..=28u32 {
                        let t = denial_look::ease_out_cubic(frame as f32 / 28.);
                        let _ = this.update(cx, |v, cx| v.finger(frame, t, cx));
                        cx.background_executor()
                            .timer(Duration::from_millis(16))
                            .await;
                    }
                    continue;
                }
                let _ = this.update_in(cx, |v, w, cx| {
                    v.act(step, w, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }
    /// The first app a swipe closes outright.
    fn swipeable(&self) -> Option<Key> {
        self.m
            .targets
            .iter()
            .find(|k| {
                self.m.group(k).is_some_and(|g| {
                    matches!(g.kind, Kind::App | Kind::Android)
                        && !g.facts.korri
                        && g.unit.is_none()
                        && !g.targets.is_empty()
                }) && !self.m.needs_auth(k)
            })
            .cloned()
    }
    /// Frame `frame` of the played swipe, `t` of the way across.
    fn finger(&mut self, frame: u32, t: f32, cx: &mut Cx) {
        if frame == 0 {
            if let Some(key) = self.swipeable() {
                self.begin(key, cx);
            }
            return;
        }
        let x = 0.78 * self.p.row_width() * t;
        let phase = if frame == 28 {
            TouchPhase::Ended
        } else {
            TouchPhase::Moved
        };
        self.update_drag(x, 0., phase, cx);
    }
    fn act(&mut self, step: Step, w: &mut Window, cx: &mut Cx) {
        let first = self.m.targets.first().cloned();
        match step {
            Step::Tab(tab) => self.switch(tab, w, cx),
            Step::Sort(col) => self.sort(col, false, cx),
            Step::Open => {
                if let Some(key) = first {
                    self.open(key, cx)
                }
            }
            Step::Close => self.close_detail(cx),
            Step::Lift => {
                if let Some(key) = self.m.targets.get(2).cloned() {
                    self.lift(key)
                }
            }
            Step::Dismiss => {
                self.menu = None;
                self.confirm = None;
            }
            Step::Confirm => {
                if let Some(key) = first {
                    self.ask(key, true)
                }
            }
            Step::Notice => self.notice = Some(Notice::info("Hades closed")),
            Step::Filter(text) => self
                .field
                .update(cx, |f, cx| f.set_text(text.to_owned(), cx)),
            Step::Menu(menu) => self.menu = Some(menu()),
            Step::Swipe => {}
            Step::Exit | Step::Tick => {
                let Some(preview) = self.preview.as_mut() else {
                    return;
                };
                if matches!(step, Step::Exit) {
                    preview.closed.extend(self.m.closing.keys().cloned());
                }
                let mut s = preview.source.sample().unwrap();
                s.groups
                    .retain(|g| !preview.closed.contains(&Key::Group(g.id.clone())));
                // The seeded data hardly moves from one sample to the
                // next: a played tick gives the busiest rows work to show.
                if matches!(step, Step::Tick) {
                    preview.beat += 1;
                    for (n, g) in s.groups.iter_mut().take(6).enumerate() {
                        let busy = 1. + 0.9 * ((preview.beat + n) % 3) as f32;
                        g.cpu = (g.cpu * busy).min(1.);
                    }
                }
                self.take(s);
            }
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

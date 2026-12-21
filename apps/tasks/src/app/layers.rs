//! Like Packages' Screens: the page and the sheet are views of their own,
//! drawn `.cached`, so what moves in one never draws the other again. Each
//! asks for its own frames while it moves; a sheet drag dirties the sheet
//! alone.
use super::*;
use denial_look::{Spring, Tween, decelerate, ease_in, ease_out_cubic, springs};
use gpui::{AnyView, StyleRefinement, WeakEntity};

/// A sheet let go faster than this closes, lp a second (the mock-up's
/// `sheetRelease`: 0.6 px a millisecond).
const FLING: f32 = 600.;

/// How the detail sheet came, where the finger holds it, and how it goes.
#[derive(Default)]
pub(super) struct SheetMotion {
    /// How far down the finger holds it.
    y: f32,
    /// Coming in, since.
    rise: Option<Tween>,
    /// Going out, since, and from how far down.
    leave: Option<(Tween, f32)>,
    /// Let go short of closing: back to its place on SNAPPY.
    back: Option<Spring>,
    /// The finger's speed down, lp a second, and its last sample.
    speed: f32,
    seen: Option<(Instant, f32)>,
}
impl SheetMotion {
    /// Comes in from under the edge, or stands there at once for a still.
    pub fn open(&mut self, look: &Look, still: bool) {
        *self = Self {
            rise: (!still).then(|| look.tween(0)),
            ..Self::default()
        };
    }
    pub fn leaving(&self) -> bool {
        self.leave.is_some()
    }
    /// Goes out from where it is.
    pub fn close(&mut self, look: &Look, now: Instant) {
        if self.leave.is_none() {
            let from = self.pulled(now);
            self.leave = Some((look.tween(motion::OUT), from));
            self.back = None;
            self.y = 0.;
        }
    }
    /// The finger holds it `y` down: direct, no spring (LIQUID_MOTION 5).
    pub fn drag(&mut self, y: f32, now: Instant) {
        if let Some((at, last)) = self.seen {
            let dt = now.saturating_duration_since(at).as_secs_f32();
            if dt > 0. {
                self.speed = 0.6 * self.speed + 0.4 * (y - last) / dt;
            }
        }
        self.seen = Some((now, y));
        self.back = None;
        self.y = y;
    }
    /// The finger let go `y` down. Says whether that closes the sheet: past
    /// `far`, or flung. Otherwise it springs back with the finger's speed.
    pub fn release(&mut self, look: &Look, far: f32, now: Instant) -> bool {
        let speed = std::mem::take(&mut self.speed);
        self.seen = None;
        if self.y > far || speed > FLING {
            return true;
        }
        let mut back = look.spring(springs::SNAPPY, self.y).pixels();
        back.kick(speed, now);
        back.set_target(0., now);
        self.back = Some(back);
        self.y = 0.;
        false
    }
    fn pulled(&mut self, now: Instant) -> f32 {
        self.y
            + self
                .back
                .as_mut()
                .map_or(0., |back| back.advance(now).max(0.))
    }
    /// Where the sheet is on a travel of `away` that takes `millis` in:
    /// how far from its place, and how dark the screen is under it.
    pub fn place(&mut self, away: f32, millis: u64, now: Instant) -> (f32, f32) {
        if let Some((leave, from)) = &self.leave {
            let t = ease_in(leave.progress(now));
            return (from + (away - from) * t, 1. - t);
        }
        let (come, shade) = self.rise.as_ref().map_or((1., 1.), |rise| {
            (
                decelerate(rise.segment(0, millis).progress(now)),
                ease_out_cubic(rise.segment(0, motion::DIM).progress(now)),
            )
        });
        (away * (1. - come) + self.pulled(now), shade)
    }
    fn moving(&self, now: Instant) -> bool {
        self.rise
            .is_some_and(|rise| rise.segment(0, motion::SLIDE).running(now))
            || self
                .leave
                .as_ref()
                .is_some_and(|(leave, _)| leave.running(now))
            || self.back.as_ref().is_some_and(|back| !back.at_rest())
    }
    fn gone(&self, now: Instant) -> bool {
        self.leave
            .as_ref()
            .is_some_and(|(leave, _)| !leave.running(now))
    }
}

pub(super) struct Layer {
    parent: WeakEntity<Tasks>,
    sheet: bool,
    pub motion: SheetMotion,
}
impl Layer {
    pub fn new(sheet: bool, cx: &mut Cx) -> Entity<Self> {
        let owner = cx.entity();
        cx.new(|cx| {
            cx.observe(&owner, |_, _, cx| cx.notify()).detach();
            Self {
                parent: owner.downgrade(),
                sheet,
                motion: SheetMotion::default(),
            }
        })
    }
    pub fn cached(entity: &Entity<Self>) -> impl IntoElement + use<> {
        AnyView::from(entity.clone()).cached(StyleRefinement::default().size_full())
    }
}
impl Render for Layer {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        if !self.sheet {
            let (page, moving, armed) = self
                .parent
                .update(cx, |v, cx| {
                    (v.content(cx), v.page_moving(), v.moves.armed())
                })
                .unwrap_or_else(|_| (div(), false, false));
            if armed {
                // The launch's clock starts with the first frame shown.
                let (parent, page) = (self.parent.clone(), cx.entity());
                window.on_next_frame(move |_, cx| {
                    let _ = parent.update(cx, |v, _| v.moves.relaunch(&v.look));
                    page.update(cx, |_, cx| cx.notify());
                });
            }
            ui::motion::drive(window, moving);
            return page;
        }
        // Gone under the edge: the detail closes for good.
        if self.motion.gone(now) {
            let parent = self.parent.clone();
            cx.defer_in(window, move |layer, _, cx| {
                layer.motion = SheetMotion::default();
                let _ = parent.update(cx, |v, cx| {
                    v.detail = None;
                    cx.notify();
                });
            });
        }
        let motion = &mut self.motion;
        let sheet = self
            .parent
            .update(cx, |v, cx| {
                div()
                    .relative()
                    .size_full()
                    .children(v.detail.clone().and_then(|k| v.sheet(&k, motion, now, cx)))
            })
            .unwrap_or_else(|_| div());
        ui::motion::drive(window, self.motion.moving(now));
        sheet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(scale: f32) -> Look {
        let mut look = Look::from_settings(&Default::default());
        look.duration_scale = scale;
        look
    }
    fn after(millis: u64) -> Instant {
        Instant::now() + Duration::from_millis(millis)
    }

    #[test]
    fn a_sheet_comes_from_under_the_edge_and_goes_back() {
        let look = look(1.);
        let mut sheet = SheetMotion::default();
        sheet.open(&look, false);
        let (down, shade) = sheet.place(800., motion::SLIDE, after(0));
        assert!(down > 790. && shade < 0.05);
        let (down, shade) = sheet.place(800., motion::SLIDE, after(motion::SLIDE + 1));
        assert_eq!((down, shade), (0., 1.));
        assert!(!sheet.moving(after(motion::SLIDE + 1)));
        sheet.close(&look, Instant::now());
        assert!(sheet.leaving() && !sheet.gone(after(motion::OUT - 20)));
        let (down, shade) = sheet.place(800., motion::SLIDE, after(motion::OUT + 1));
        assert!(down > 799.9 && shade < 0.001);
        assert!(sheet.gone(after(motion::OUT + 1)));
    }

    #[test]
    fn a_pull_past_a_quarter_or_a_fling_closes_and_a_short_one_springs_back() {
        let look = look(1.);
        let now = Instant::now();
        let mut far = SheetMotion::default();
        far.drag(300., now);
        assert!(far.release(&look, 250., now));
        let mut short = SheetMotion::default();
        short.drag(100., now);
        assert!(!short.release(&look, 250., now));
        // It starts back from where the finger left it, and comes to rest.
        assert!((short.place(800., motion::SLIDE, now).0 - 100.).abs() < 1.);
        assert!(short.moving(now));
        let mut at = now;
        for _ in 0..120 {
            at += Duration::from_millis(16);
            short.place(800., motion::SLIDE, at);
        }
        assert_eq!(short.place(800., motion::SLIDE, at).0, 0.);
        assert!(!short.moving(at));
        // 80 lp in 50 ms is faster than the fling.
        let mut flung = SheetMotion::default();
        flung.drag(0., now);
        flung.drag(80., now + Duration::from_millis(50));
        assert!(flung.release(&look, 250., now + Duration::from_millis(50)));
    }

    #[test]
    fn a_still_and_reduced_motion_show_the_sheet_in_its_place() {
        let mut still = SheetMotion::default();
        still.open(&look(1.), true);
        assert_eq!(still.place(800., motion::SLIDE, Instant::now()), (0., 1.));
        let mut reduced = SheetMotion::default();
        reduced.open(&look(0.), false);
        assert_eq!(reduced.place(800., motion::SLIDE, Instant::now()), (0., 1.));
        assert!(!reduced.moving(Instant::now()));
    }
}

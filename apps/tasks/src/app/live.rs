//! The meter by a row's value, and how it pours to a new value once a
//! second without the page being laid out again.
//!
//! A sample changes the page once: the words and the order. A fill that
//! then pours for a third of a second would draw the whole list on every
//! frame of it, so the page leaves a moving fill out, says where it is, and
//! this layer paints it over the page, which GPUI keeps as its last frame
//! (denial-apps AGENTS.md, rules 3 and 4). While the page moves by itself,
//! or where a fill is under a bar, the page paints the fill as before.
use super::moves::level;
use super::*;
use denial_look_gpui::control;
use denial_look::{Spring, springs};
use gpui::{Bounds, ContentMask, Hsla, Pixels, canvas};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// The meter by a row's value: a 48 by 4 track.
pub(super) const TRACK: f32 = 48.;
const TRACK_HEIGHT: f32 = 4.;
/// A change that moves the fill's end less than this is not worth a pour.
const SEEN: f32 = 0.25;

/// A fill the page left to the layer: whose it is, where its track is, what
/// clips it, and its colour.
struct Mark {
    key: Key,
    bounds: Bounds<Pixels>,
    mask: ContentMask<Pixels>,
    ink: Hsla,
}

#[derive(Default)]
pub(super) struct Fills {
    /// The share each row's meter shows, and the page frame that last drew it.
    levels: HashMap<Key, (Spring, u64)>,
    frame: u64,
    marks: Vec<Mark>,
    /// The window between the bars, top and bottom: a fill wholly in it has
    /// nothing of the page over it.
    free: (f32, f32),
}
impl Fills {
    /// A new frame of the page: it says again which fills it leaves out.
    pub fn begin(&mut self, free: (f32, f32)) {
        self.frame += 1;
        self.marks.clear();
        self.free = free;
    }
    /// A sample came: forget the rows the page no longer draws, so one that
    /// scrolls back in shows its value at once.
    pub fn prune(&mut self) {
        let frame = self.frame;
        self.levels.retain(|_, (_, seen)| *seen == frame);
    }
}

/// The fill of a track in `bounds` at `level`. A share above nothing shows
/// at least a dot, so it reads apart from zero.
fn paint_level(window: &mut Window, bounds: Bounds<Pixels>, level: f32, ink: Hsla) {
    let level = level.clamp(0., 1.);
    if level <= 0. {
        return;
    }
    let width = (bounds.size.width * level).max(bounds.size.height);
    let fill = Bounds::new(bounds.origin, gpui::size(width, bounds.size.height));
    window.paint_quad(gpui::fill(fill, ink).corner_radii(bounds.size.height / 2.));
}

/// Paints the fills the page left out, each where its track is.
pub(super) struct Live {
    fills: Rc<RefCell<Fills>>,
}
impl Live {
    pub fn new(fills: Rc<RefCell<Fills>>) -> Self {
        Self { fills }
    }
}
impl Render for Live {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        let fills = self.fills.clone();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let now = Instant::now();
                let mut fills = fills.borrow_mut();
                let Fills { levels, marks, .. } = &mut *fills;
                let mut moving = false;
                for mark in marks.iter() {
                    let Some((at, _)) = levels.get_mut(&mark.key) else {
                        continue;
                    };
                    let level = at.advance(now);
                    moving |= !at.at_rest();
                    window.with_content_mask(Some(mark.mask), |window| {
                        paint_level(window, mark.bounds, level, mark.ink)
                    });
                }
                // Only this layer draws the next frame.
                ui::motion::drive(window, moving);
            },
        )
        .absolute()
        .inset_0()
    }
}

impl Tasks {
    /// The spring a fill pours on: LIQUID_MOTION's level on a phone, the
    /// shell's SETTLE beside a desk's list. None where a fill steps: a
    /// phone with Liquid animations off.
    fn pour(&self) -> Option<denial_look::SpringParams> {
        if self.p.wide {
            Some(springs::SETTLE)
        } else {
            self.liquid.then(level)
        }
    }
    /// What `key`'s meter shows this frame on its way to `target`, and
    /// whether it still moves.
    fn level(&self, key: &Key, target: f32) -> (f32, bool) {
        let mut fills = self.fills.borrow_mut();
        let frame = fills.frame;
        let now = self.now;
        // A row that comes with the window pours in from nothing.
        let start = if self.moves.launch.is_some() {
            0.
        } else {
            target
        };
        if !fills.levels.contains_key(key) {
            let at = self.look.spring(springs::SETTLE, start);
            fills.levels.insert(key.clone(), (at, frame));
        }
        let Some((at, seen)) = fills.levels.get_mut(key) else {
            return (target, false);
        };
        *seen = frame;
        if (at.target() - target).abs() * TRACK >= SEEN {
            match self.pour() {
                Some(params) => {
                    // Keeps its place and its speed: a new value bends the
                    // pour, it does not restart it.
                    let (value, velocity) = (at.value(), at.velocity());
                    *at = self.look.spring(params, value);
                    at.kick(velocity, now);
                    at.set_target(target, now);
                }
                None => at.jump(target),
            }
        } else if at.at_rest() && at.value() != target {
            at.jump(target);
        }
        (at.advance(now), !at.at_rest())
    }
    /// What a fill the page paints itself shows on its way to `target`:
    /// it pours while the page moves, and steps where nothing else does.
    pub(super) fn fill_level(&self, key: &Key, target: f32) -> f32 {
        match self.level(key, target) {
            (level, true) if self.page_moving() => level,
            _ => target,
        }
    }
    /// The meter by a value: the share of the phone on a 48 track, `fade`
    /// of it showing.
    pub(super) fn meter(&self, key: &Key, share: Option<f32>, fade: f32) -> Div {
        let target = share.unwrap_or_default().clamp(0., 1.);
        let (level, moving) = self.level(key, target);
        let ink = solid(self.look.accent);
        let track = div()
            .relative()
            .flex_none()
            .w(px(TRACK))
            .h(px(TRACK_HEIGHT))
            .rounded_full()
            .bg(control(&self.look).bare());
        // The page draws the fill while it stands, and on every frame it
        // draws anyway.
        let (shown, left) = if !moving {
            (target, false)
        } else if self.page_moving() {
            (level, false)
        } else {
            (target, true)
        };
        let fills = self.fills.clone();
        let key = left.then(|| key.clone());
        let faded = ink.opacity(fade);
        track.child(
            canvas(
                move |bounds, window, _| {
                    let mut fills = fills.borrow_mut();
                    let (top, bottom) = fills.free;
                    let free = bounds.top() >= px(top) && bounds.bottom() <= px(bottom);
                    let Some(key) = key.filter(|_| free) else {
                        return false;
                    };
                    fills.marks.push(Mark {
                        key,
                        bounds,
                        mask: window.content_mask(),
                        ink: faded,
                    });
                    true
                },
                move |bounds, left, window, _| {
                    // The row's own fade applies here; the layer has `faded`.
                    if !left {
                        paint_level(window, bounds, shown, ink);
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
    }
}

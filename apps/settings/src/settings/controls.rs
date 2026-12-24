//! The controls a setting row holds, drawn from the look's theme: a
//! slider (a bar with a handle, or a line with a thumb), and a segmented
//! choice (a slab under the picked option), side by side while every
//! option keeps its words, stacked below that; and a pad, which follows
//! a finger both ways, as the colour wheels do.

use std::rc::Rc;

use denial_look::theme::Fill;
use denial_look_gpui::parts::Choice;
use denial_look_gpui::{Ground, control, control_radius, pressed_fill, say, solid};
use gpui::{
    Bounds, Context, DispatchPhase, Div, ElementId, HitboxBehavior, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollEvent, ScrollSource, Stateful,
    TouchDragEvent, TouchPhase, canvas, div, prelude::*, px, relative,
};

use super::page::OnSlide;
use super::{OnPick, Settings};

/// What a finger or the mouse does on a pad.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pad {
    Down,
    Move,
    Up,
}

/// What a pad does with where the finger is, as fractions of its size.
pub(super) type OnPad = Rc<dyn Fn(&mut Settings, (f32, f32), Pad, &mut Context<Settings>)>;

/// Where a pad takes a touch as it lands.
#[derive(Clone, Copy)]
pub(super) enum Handle {
    /// Anywhere on it: only for a pad that keeps nothing, such as Hold to
    /// compare, which shows the screen without its grade while held.
    Whole,
    /// A fingertip around this point, in fractions of the pad's size: the
    /// puck a finger drags.
    At(f32, f32),
}

impl Handle {
    /// Whether a finger landing at `at` on a pad in `bounds` holds it.
    fn holds(self, at: Point<Pixels>, bounds: Bounds<Pixels>, reach: Pixels) -> bool {
        match self {
            Handle::Whole => true,
            Handle::At(x, y) => {
                let middle =
                    bounds.origin + gpui::point(bounds.size.width * x, bounds.size.height * y);
                (at - middle).magnitude() <= f64::from(reach)
            }
        }
    }
}

/// A slider's sizes, in the app's units, for the theme and the input.
#[derive(Clone, Copy)]
struct SliderShape {
    hit: f32,
    rail: f32,
    thumb: f32,
    /// A disc rides on a line; otherwise a thin handle stands in a bar.
    disc: bool,
    /// From the hit band's ends to where the thumb's centre can go.
    pad: f32,
}

impl Settings {
    fn slider_shape(&self) -> SliderShape {
        let sizes = &self.theme().sizes;
        let (hit, rail, thumb) = (
            self.m(sizes.slider_hit),
            self.m(sizes.rail),
            self.m(sizes.thumb),
        );
        let disc = thumb > rail;
        SliderShape {
            hit,
            rail,
            thumb,
            disc,
            pad: if disc {
                thumb / 2.0
            } else {
                self.m(self.theme().space.gutter)
            },
        }
    }

    /// How far a slider stands from the words over it, given `gap` between
    /// the words and its thumb: a disc's hit band reaches past the thumb
    /// into the row's padding, so the thumb, not the band, keeps the gap.
    pub(super) fn slider_reach(&self, gap: f32) -> f32 {
        let shape = self.slider_shape();
        if shape.disc {
            gap - (shape.hit - shape.thumb) / 2.0
        } else {
            gap
        }
    }

    /// A slider across the row. A finger moves it sideways; a finger that
    /// moves up or down scrolls the page and leaves it where it is.
    pub(super) fn slider(
        &self,
        key: ElementId,
        (level, mark): (f32, Option<f32>),
        live: bool,
        cx: &mut Context<Self>,
        slide: OnSlide,
    ) -> Div {
        let level = level.clamp(0.0, 1.0);
        let shape = self.slider_shape();
        let drawn = if shape.disc {
            self.slider_line(shape, level, mark)
        } else {
            self.slider_bar(shape, level, mark)
        };
        let slider = div().relative().h(px(shape.hit)).child(drawn);
        if !live {
            return slider;
        }
        slider.child(self.slider_input(key, shape.pad, cx, slide))
    }

    /// What takes a slider's touches and pointer: the level under the
    /// finger, `edge` in from the band's ends.
    ///
    /// A touch is not claimed when it lands. GPUI waits until the finger
    /// has moved past its touch slop, then makes it a tap (a press here)
    /// or a pan along the way it moved most. A sideways pan that starts on
    /// the slider moves it; an up-and-down one scrolls the page. Claiming
    /// the touch as it landed, as this did, made every scroll that started
    /// on a slider move it to the finger.
    pub(super) fn slider_input(
        &self,
        key: ElementId,
        edge: f32,
        cx: &mut Context<Self>,
        slide: OnSlide,
    ) -> impl IntoElement {
        let view = cx.weak_entity();
        let momentum = self.slider_momentum.clone();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                let pad = px(edge);
                let level_at =
                    move |x: Pixels| (x - bounds.left() - pad) / (bounds.size.width - pad * 2.);
                let pan_view = view.clone();
                let pan_hitbox = hitbox.clone();
                let (pan_slide, down_slide, move_slide) =
                    (slide.clone(), slide.clone(), slide.clone());
                // Catching a fling sends Ended. A fresh down also clears
                // a release that GPUI never followed with momentum.
                let reset = momentum.clone();
                window.on_mouse_event(move |event: &TouchDragEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture && event.phase == TouchPhase::Started {
                        reset.set(false);
                    }
                });
                let pan_key = key.clone();
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    if event.source != ScrollSource::Touch {
                        return;
                    }
                    let step = event.delta.pixel_delta(window.line_height());
                    if phase == DispatchPhase::Capture {
                        // A slider can move away from the pan's origin during
                        // page arrival. Never hit-test its fling again.
                        let swallow = momentum.get()
                            && event.touch_phase != TouchPhase::Started
                            && step.x.abs() > step.y.abs();
                        if event.touch_phase != TouchPhase::Moved {
                            momentum.set(false);
                        }
                        if swallow {
                            cx.stop_propagation();
                        }
                        return;
                    }
                    let ours = pan_view
                        .read_with(cx, |this, _| this.sliding.as_ref() == Some(&pan_key))
                        .unwrap_or(false);
                    // A pan's steps all target where it started, so one
                    // that started on the slider and runs sideways is its.
                    let sideways = step.x.abs() > step.y.abs() && pan_hitbox.is_hovered(window);
                    if !ours && !sideways {
                        return;
                    }
                    // The page scrolls up and down only, and GPUI would
                    // turn a sideways step into one of those.
                    cx.stop_propagation();
                    let phase = event.touch_phase;
                    if !ours && phase != TouchPhase::Started {
                        // The fling after the finger let go, or a pan
                        // begun by catching the page's fling.
                        return;
                    }
                    let _ = pan_view.update(cx, |this, cx| {
                        if phase == TouchPhase::Started {
                            this.sliding = Some(pan_key.clone());
                            this.slid_to = event.position.x;
                        }
                        this.slid_to += step.x;
                        let done = matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled);
                        if done {
                            this.sliding = None;
                            momentum.set(phase == TouchPhase::Ended);
                        }
                        pan_slide(this, level_at(this.slid_to), done, cx);
                    });
                });
                let down_view = view.clone();
                let down_key = key.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase.bubble()
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        let _ = down_view.update(cx, |this, cx| {
                            this.sliding = Some(down_key.clone());
                            down_slide(this, level_at(event.position.x), false, cx);
                        });
                    }
                });
                let move_view = view.clone();
                let move_key = key.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
                        let _ = move_view.update(cx, |this, cx| {
                            if this.sliding.as_ref() == Some(&move_key) {
                                move_slide(this, level_at(event.position.x), false, cx);
                            }
                        });
                    }
                });
                let up_key = key.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() && event.button == MouseButton::Left {
                        let _ = view.update(cx, |this, cx| {
                            if this.sliding.as_ref() == Some(&up_key) {
                                this.sliding = None;
                                slide(this, level_at(event.position.x), true, cx);
                            }
                        });
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }

    /// The design language's slider: a thin rail in the control tier, the
    /// quantity's fill up to the level, a disc of the ink on it, and a tick
    /// where one range of the level ends and the next begins.
    fn slider_line(&self, shape: SliderShape, level: f32, mark: Option<f32>) -> Div {
        let states = &self.theme().states;
        let (rail, fill, ink) = (
            control(&self.look).bare(),
            self.state(states.quantity),
            self.ink(),
        );
        let middle = (shape.hit - shape.rail) / 2.0;
        let tick = (
            shape.rail / 3.0,
            shape.rail + self.m(self.theme().space.gap_control),
        );
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(shape.pad))
            .right(px(shape.pad))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(middle))
                    .h(px(shape.rail))
                    .rounded_full()
                    .bg(rail),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .w(relative(level))
                    .top(px(middle))
                    .h(px(shape.rail))
                    .rounded_full()
                    .bg(fill),
            )
            .children(mark.map(|mark| {
                div()
                    .absolute()
                    .left(relative(mark.clamp(0.0, 1.0)))
                    .ml(px(-tick.0 / 2.0))
                    .top(px((shape.hit - tick.1) / 2.0))
                    .w(px(tick.0))
                    .h(px(tick.1))
                    .rounded_full()
                    .bg(self.ink3())
            }))
            .child(
                div()
                    .absolute()
                    .left(relative(level))
                    .ml(px(-shape.thumb / 2.0))
                    .top(px((shape.hit - shape.thumb) / 2.0))
                    .size(px(shape.thumb))
                    .rounded_full()
                    .bg(ink),
            )
    }

    /// Denial's own slider: a bar in the control fill, the quantity up to
    /// the level, and a thin handle at its end, set in from the bar's ends.
    fn slider_bar(&self, shape: SliderShape, level: f32, mark: Option<f32>) -> Div {
        let space = &self.theme().space;
        let radius = control_radius(&self.look);
        let top = px((shape.hit - shape.rail) / 2.);
        // The handle stands this far inside the bar, and the fill stops
        // this short of it.
        let (inside, short) = (self.m(space.gap_control), self.m(space.gap_line));
        let bar = div()
            .absolute()
            .left_0()
            .right_0()
            .top(top)
            .h(px(shape.rail))
            .rounded(radius)
            .bg(control(&self.look).bare());
        let travel = div()
            .absolute()
            .top(top)
            .h(px(shape.rail))
            .left(px(shape.pad))
            .right(px(shape.pad))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(relative(level))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(-px(shape.pad))
                            .right(px(shape.thumb / 2. + short))
                            .rounded_l(radius)
                            .bg(self.state(self.theme().states.quantity)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(level))
                    .ml(-px(shape.thumb / 2.))
                    .top(px(inside))
                    .bottom(px(inside))
                    .w(px(shape.thumb))
                    .rounded_full()
                    .bg(self.ink()),
            )
            .children(mark.map(|mark| self.slider_notches(shape, mark, level)));
        div().absolute().inset_0().child(bar).child(travel)
    }

    /// Short notches on the bar's top and bottom edges at `mark`, in the
    /// ink of what they sit on: the accent's below the level, the muted
    /// text's beyond it.
    fn slider_notches(&self, shape: SliderShape, mark: f32, level: f32) -> Div {
        let ink = if mark < level {
            self.look.on_accent
        } else {
            self.look.palette.secondary
        };
        let (width, length) = (shape.thumb / 2.0, self.m(self.theme().space.gutter));
        let notch = || {
            div()
                .absolute()
                .left_0()
                .w(px(width))
                .h(px(length))
                .rounded_full()
                .bg(solid(ink))
        };
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(relative(mark.clamp(0.0, 1.0)))
            .ml(-px(width / 2.))
            .w(px(width))
            .child(notch().top_0())
            .child(notch().bottom_0())
    }

    /// Whether `options` stack: side by side only while every option keeps
    /// its words.
    fn segments_stack(&self, options: &[&str]) -> bool {
        let longest = options
            .iter()
            .map(|option| say(*option).chars().count())
            .max()
            .unwrap_or(0) as f32;
        // An average glyph is a little over half the text's size; each
        // option keeps room around its words.
        let room = self.m(self.theme().space.label_above);
        let need = options.len() as f32
            * (longest * self.body_size() * super::kit::GLYPH_SHARE + room)
            + 2.0 * self.row_pad();
        self.plan.content > 0.0 && self.plan.content < need
    }

    /// The options side by side, a slab under the picked one that slides to
    /// another when it is picked; stacked when they do not fit. Named by its
    /// options: two on one page keep their taps and slabs apart.
    pub(super) fn segmented(
        &self,
        options: &'static [&'static str],
        picked: usize,
        live: bool,
        cx: &mut Context<Self>,
        pick: OnPick,
    ) -> Stateful<Div> {
        let states = &self.theme().states;
        let quiet = !matches!(states.picked, Fill::Accent);
        let tracked = !matches!(states.segment_track, Fill::Clear);
        let height = self.m(self.theme().sizes.segment);
        // Denial's own sets the options into a track; the design language
        // sets them straight into the group.
        let pad = if tracked {
            (self.m(self.theme().sizes.target) - height) / 4.0
        } else {
            0.0
        };
        let corner = if tracked {
            self.look.nested(control_radius(&self.look).as_f32(), pad)
        } else {
            self.look.nested(self.group_corner(), self.row_pad())
        };
        let stack = self.segments_stack(options);
        let count = options.len().max(1) as f32;
        let track = Ground::of(&self.look, states.segment_track);
        let choice = Choice::in_track(&self.look);
        let marker = (picked < options.len()).then(|| {
            div()
                .absolute()
                .top(px(pad))
                .bottom(px(pad))
                .left(px(pad))
                .right_0()
                .child(self.sprung("picked", picked as f32, move |at| {
                    let at = at.clamp(0.0, count - 1.0) / count;
                    let place = div().absolute();
                    let place = if stack {
                        place
                            .left_0()
                            .right(px(pad))
                            .top(relative(at))
                            .h(relative(1.0 / count))
                    } else {
                        place
                            .top_0()
                            .bottom_0()
                            .left(relative(at))
                            .w(relative(1.0 / count))
                    };
                    place.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .bottom(px(if stack { pad } else { 0.0 }))
                            .right(px(if stack { 0.0 } else { pad }))
                            .rounded(px(corner))
                            .bg(choice.picked),
                    )
                }))
        });
        let picked_ink = choice.ink(1.0);
        let rest_ink = track.reads(match quiet {
            true => self.look.palette.tertiary,
            false => self.look.palette.foreground,
        });
        let lit = track.inked(rest_ink);
        let rest_ink = solid(rest_ink);
        let size = if quiet {
            self.body_size()
        } else {
            self.title_size()
        };
        let segments = options.iter().enumerate().map(|(ix, option)| {
            let segment = div()
                .id(ix)
                .flex_1()
                .min_w_0()
                .h(px(height))
                .flex()
                .items_center()
                .px(px(self.m(self.theme().space.gap_control)))
                .when(!stack, |segment| segment.justify_center())
                .rounded(px(corner))
                .truncate()
                .text_size(px(size))
                .font_weight(self.strong())
                .text_color(if ix == picked { picked_ink } else { rest_ink })
                .child(say(*option));
            if ix != picked && live {
                let pick = pick.clone();
                let lit = lit.lit_over(pressed_fill(&self.look));
                self.tappable_as(segment, lit, cx, move |this, window, cx| {
                    pick(this, ix, window, cx)
                })
            } else {
                segment
            }
        });
        div()
            .id(ElementId::Name(options.join("/").into()))
            .relative()
            .flex()
            .when(stack, |choice| choice.flex_col())
            .p(px(pad))
            .gap(px(pad))
            .rounded(control_radius(&self.look))
            .bg(track.bare())
            .children(marker)
            .children(segments)
    }

    /// A surface over `key`'s element that follows one finger or the mouse
    /// from press to release, both ways.
    ///
    /// A pad cannot tell a drag from a scroll by the way the finger moves,
    /// so it takes a touch as it lands only on its `handle`, and the page
    /// does not scroll under that finger. A touch that lands anywhere else
    /// is GPUI's to resolve, as on a slider: a tap presses the pad there,
    /// and a pan scrolls the page and leaves the pad as it was.
    pub(super) fn pad(
        &self,
        key: ElementId,
        handle: Handle,
        cx: &mut Context<Self>,
        on: OnPad,
    ) -> impl IntoElement {
        let view = cx.weak_entity();
        // A fingertip around the handle's middle.
        let reach = px(self.m(self.theme().sizes.target) / 2.0);
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                let at = move |point: Point<Pixels>| {
                    (
                        (point.x - bounds.left()) / bounds.size.width,
                        (point.y - bounds.top()) / bounds.size.height,
                    )
                };
                let (touch_view, touch_hitbox, touch_key, touch_on) =
                    (view.clone(), hitbox.clone(), key.clone(), on.clone());
                window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let started = event.phase == TouchPhase::Started;
                    if started
                        && !(touch_hitbox.is_hovered(window)
                            && handle.holds(event.position, bounds, reach))
                    {
                        return;
                    }
                    let pad = match event.phase {
                        TouchPhase::Started => Pad::Down,
                        TouchPhase::Ended | TouchPhase::Cancelled => Pad::Up,
                        _ => Pad::Move,
                    };
                    let taken = touch_view.update(cx, |this, cx| {
                        if started {
                            this.sliding = Some(touch_key.clone());
                        } else if this.sliding.as_ref() != Some(&touch_key) {
                            return false;
                        }
                        if pad == Pad::Up {
                            this.sliding = None;
                        }
                        touch_on(this, at(event.position), pad, cx);
                        true
                    });
                    if started && taken.unwrap_or(false) {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                });
                let (down_view, down_key, down_on) = (view.clone(), key.clone(), on.clone());
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase.bubble()
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        let _ = down_view.update(cx, |this, cx| {
                            this.sliding = Some(down_key.clone());
                            down_on(this, at(event.position), Pad::Down, cx);
                        });
                    }
                });
                let (move_view, move_key, move_on) = (view.clone(), key.clone(), on.clone());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
                        let _ = move_view.update(cx, |this, cx| {
                            if this.sliding.as_ref() == Some(&move_key) {
                                move_on(this, at(event.position), Pad::Move, cx);
                            }
                        });
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() && event.button == MouseButton::Left {
                        let _ = view.update(cx, |this, cx| {
                            if this.sliding.as_ref() == Some(&key) {
                                this.sliding = None;
                                on(this, at(event.position), Pad::Up, cx);
                            }
                        });
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }
}

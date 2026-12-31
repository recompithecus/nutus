//! The bars of a plugin's `meters` row: how much of something is left, cut
//! at an even spend. What lies over the cut may run out unused and warms
//! toward the error colour; what is missing under it is hatched. The
//! geometry is worked out in shares of the bar (`spans`), so it is tested
//! without a window; the canvas only draws it.

use denial_look::lerp_rgb;
use denial_look::words::{fill, tr};
use denial_look_gpui::solid;
use gpui::{
    Bounds, Div, FontWeight, Hsla, PathBuilder, Pixels, Point, Window, canvas, div, point,
    prelude::*, px, size,
};
use serde::Deserialize;

use super::Settings;
use super::plugin_rows::{BODY_SIZE, CAPTION_SIZE, GAP_CONTROL};

/// What a colour says: nothing, that something runs out unused or soon, or
/// that it runs out early.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Tone {
    #[default]
    None,
    Warning,
    Bad,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(super) struct Bar {
    pub(super) label: String,
    /// What is left, in percent.
    pub(super) remaining: f32,
    /// What an even spend would have left by now, in percent.
    #[serde(default)]
    pub(super) pace: Option<f32>,
    /// The percent points a refill adds, on a bar after one.
    #[serde(default)]
    pub(super) added: Option<f32>,
    pub(super) value: String,
    #[serde(default)]
    pub(super) reset: String,
    #[serde(default)]
    pub(super) tone: Tone,
}

/// The longest text of each column, in characters: bars that show together
/// start and end at the same place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Columns {
    label: usize,
    value: usize,
    reset: usize,
}

impl Columns {
    pub(super) fn of<'a>(bars: impl Iterator<Item = &'a Bar>) -> Self {
        bars.fold(Self::default(), |widest, bar| Self {
            label: widest.label.max(bar.label.chars().count()),
            value: widest.value.max(bar.value.chars().count()),
            reset: widest.reset.max(bar.reset.chars().count()),
        })
    }
}

/// A place along a bar: a share of its width, and how many halves of the
/// cut past it.
type Place = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Paint {
    Track,
    Level,
    /// Over an even spend, this hot (0 to 1).
    Surplus(f32),
    /// Missing under an even spend.
    Short,
}

/// The stretches of `bar`, in the order they are drawn.
fn spans(bar: &Bar) -> Vec<(Place, Place, Paint)> {
    let left = (bar.remaining / 100.0).clamp(0.0, 1.0);
    let pace = bar.pace.map(|pace| (pace / 100.0).clamp(0.0, 1.0));
    // At either end there is nothing to cut off.
    let cut = pace.filter(|pace| (0.01..0.99).contains(pace));
    let (start, end) = ((0.0, 0.0), (1.0, 0.0));
    let mut spans = match cut {
        Some(cut) => vec![
            (start, (cut, -1.0), Paint::Track),
            ((cut, 1.0), end, Paint::Track),
        ],
        None => vec![(start, end, Paint::Track)],
    };
    match cut.filter(|cut| left > *cut) {
        Some(cut) => {
            spans.push((start, (cut, -1.0), Paint::Level));
            let over = match bar.tone {
                Tone::Warning => Paint::Surplus(heat(left, cut)),
                _ => Paint::Level,
            };
            spans.push(((cut, 1.0), (left, 0.0), over));
        }
        None if left > 0.0 => spans.push((start, (left, 0.0), Paint::Level)),
        None => {}
    }
    if let Some(pace) = pace.filter(|pace| bar.tone == Tone::Bad && *pace > left) {
        let end = if cut.is_some() { -1.0 } else { 0.0 };
        spans.push(((left, 0.0), (pace, end), Paint::Short));
    }
    spans
}

/// How hard what is left would have to be spent to use it up: 0 at an even
/// spend, 1 at eight times that.
fn heat(left: f32, pace: f32) -> f32 {
    (left / pace).log(8.0).clamp(0.0, 1.0)
}

/// A bar in words, for a screen reader: the colours say none of it there.
fn spoken(bar: &Bar) -> String {
    let share = format!("{}", bar.remaining.round());
    let mut said = fill(
        "{label}: {share}% left",
        &[("label", &bar.label), ("share", &share)],
    );
    let mut add = |more: String| {
        said.push_str(", ");
        said.push_str(&more);
    };
    if let Some(points) = bar.added.filter(|points| *points > 0.0) {
        let points = format!("{}", points.round());
        add(fill("{points} points added", &[("points", &points)]));
    }
    if !bar.reset.is_empty() {
        add(fill("resets in {time}", &[("time", &bar.reset)]));
    }
    match bar.tone {
        Tone::None => {}
        Tone::Warning => add(tr("some may expire unused").to_owned()),
        Tone::Bad if bar.remaining <= 0.0 => add(tr("empty").to_owned()),
        Tone::Bad => add(tr("runs out early").to_owned()),
    }
    said
}

/// A column that holds `chars` characters of text `size` large.
pub(super) fn column(chars: usize, size: f32) -> Pixels {
    px(chars as f32 * size * 0.64)
}

impl Settings {
    /// The ink of `tone`; `plain` where it says nothing.
    pub(super) fn tone_ink(&self, tone: Tone, plain: Hsla) -> Hsla {
        match tone {
            Tone::None => plain,
            Tone::Warning => solid(self.look.warning()),
            Tone::Bad => solid(self.look.palette.error),
        }
    }

    /// `bars` under each other, each `height` high between its name and its
    /// numbers.
    pub(super) fn meters(&self, bars: &[Bar], columns: Columns, height: f32) -> Div {
        let gap = GAP_CONTROL;
        let small = CAPTION_SIZE;
        div()
            .flex()
            .flex_col()
            .gap(px(gap))
            .children(bars.iter().enumerate().map(|(ix, bar)| {
                div()
                    .id(ix)
                    .role(gpui::Role::Meter)
                    .aria_label(spoken(bar))
                    .flex()
                    .items_center()
                    .gap(px(gap))
                    .child(
                        self.plugin_body_text(bar.label.clone(), self.plugin_ink2())
                            .text_size(px(small))
                            .flex_none()
                            .whitespace_nowrap()
                            .w(column(columns.label, small)),
                    )
                    .child(self.meter(bar, height))
                    .child(
                        self.plugin_body_text(bar.value.clone(), self.plugin_ink())
                            .font_weight(FontWeight::MEDIUM)
                            .flex_none()
                            .whitespace_nowrap()
                            .text_right()
                            .w(column(columns.value, BODY_SIZE)),
                    )
                    .child(
                        self.plugin_body_text(
                            bar.reset.clone(),
                            self.tone_ink(bar.tone, self.plugin_ink2()),
                        )
                        .text_size(px(small))
                        .flex_none()
                        .whitespace_nowrap()
                        .text_right()
                        .w(column(columns.reset, small)),
                    )
            }))
    }

    fn meter(&self, bar: &Bar, height: f32) -> Div {
        let (warning, error) = (self.look.warning(), self.look.palette.error);
        let drawn: Vec<_> = spans(bar)
            .into_iter()
            .map(|(from, to, paint)| {
                let ink = match paint {
                    Paint::Track => solid(self.look.palette.control),
                    Paint::Level => self.plugin_ink2(),
                    Paint::Surplus(heat) => solid(lerp_rgb(warning, error, heat * 0.55)),
                    Paint::Short => solid(error),
                };
                (from, to, paint, ink)
            })
            .collect();
        div().flex_1().min_w_0().h(px(height)).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let (width, height) = (bounds.size.width, bounds.size.height);
                    // Half the cut, as a share of the bar's height.
                    let half = height * 0.2;
                    let at = |(share, halves): Place| {
                        (width * share + half * halves).clamp(px(0.), width)
                    };
                    for (from, to, paint, ink) in &drawn {
                        let (from, to) = (at(*from), at(*to));
                        if to <= from {
                            continue;
                        }
                        let stretch = Bounds::new(
                            point(bounds.origin.x + from, bounds.origin.y),
                            size(to - from, height),
                        );
                        if *paint == Paint::Short {
                            hatch(stretch, *ink, window);
                        } else {
                            let corner = height.min(to - from) / 2.0;
                            window.paint_quad(gpui::fill(stretch, *ink).corner_radii(corner));
                        }
                    }
                },
            )
            .size_full(),
        )
    }
}

/// Slanted lines over `bounds`, inside its round ends.
fn hatch(bounds: Bounds<Pixels>, ink: Hsla, window: &mut Window) {
    let (left, top) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let round = capsule(width, height);
    for strip in strips(width, height) {
        let cut = within(&round, |(x, y)| x + y * slant() - strip);
        let cut = within(&cut, |(x, y)| strip + height * 0.22 - x - y * slant());
        let mut points = cut.iter().map(|(x, y)| point(px(left + x), px(top + y)));
        let Some(first) = points.next() else {
            continue;
        };
        let mut path = PathBuilder::fill();
        path.move_to(first);
        points.for_each(|at: Point<Pixels>| path.line_to(at));
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, ink);
        }
    }
}

/// How far a hatch line leans for each unit it goes down.
fn slant() -> f32 {
    25_f32.to_radians().tan()
}

/// Where each hatch line starts along the top of a stretch.
fn strips(width: f32, height: f32) -> impl Iterator<Item = f32> {
    let step = height.max(1.0) * 0.66;
    let count = ((width + height * slant()) / step).ceil().max(0.0) as usize;
    (0..count).map(move |ix| ix as f32 * step)
}

/// The outline of a stretch with round ends.
fn capsule(width: f32, height: f32) -> Vec<(f32, f32)> {
    let radius = height.min(width) / 2.0;
    let corner = |x: f32, y: f32, from: f32| {
        (0..=6).map(move |step| {
            let turn = (from + step as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
            (x + radius * turn.cos(), y + radius * turn.sin())
        })
    };
    corner(width - radius, height - radius, 0.0)
        .chain(corner(radius, height - radius, 1.0))
        .chain(corner(radius, radius, 2.0))
        .chain(corner(width - radius, radius, 3.0))
        .collect()
}

/// The part of the convex `shape` where `inside` is not negative.
fn within(shape: &[(f32, f32)], inside: impl Fn((f32, f32)) -> f32) -> Vec<(f32, f32)> {
    let mut kept = Vec::with_capacity(shape.len() + 2);
    for (ix, &to) in shape.iter().enumerate() {
        let from = shape[(ix + shape.len() - 1) % shape.len()];
        let (a, b) = (inside(from), inside(to));
        if (a < 0.0) != (b < 0.0) {
            let t = a / (a - b);
            kept.push((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
        }
        if b >= 0.0 {
            kept.push(to);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(remaining: f32, pace: Option<f32>, tone: Tone) -> Bar {
        Bar {
            label: "7d".into(),
            remaining,
            pace,
            added: None,
            value: remaining.to_string(),
            reset: "3h".into(),
            tone,
        }
    }

    fn painted(bar: &Bar) -> Vec<(Place, Place, Paint)> {
        spans(bar)
            .into_iter()
            .filter(|span| span.2 != Paint::Track)
            .collect()
    }

    #[test]
    fn a_bar_without_a_pace_is_one_level_on_one_track() {
        assert_eq!(
            spans(&bar(40.0, None, Tone::None)),
            [
                ((0.0, 0.0), (1.0, 0.0), Paint::Track),
                ((0.0, 0.0), (0.4, 0.0), Paint::Level),
            ]
        );
    }

    #[test]
    fn what_lies_over_an_even_spend_is_a_surplus_and_warms() {
        let drawn = painted(&bar(80.0, Some(50.0), Tone::Warning));
        assert_eq!(drawn[0], ((0.0, 0.0), (0.5, -1.0), Paint::Level));
        assert_eq!((drawn[1].0, drawn[1].1), ((0.5, 1.0), (0.8, 0.0)));
        assert!(matches!(drawn[1].2, Paint::Surplus(_)));
        assert!(heat(0.73, 0.583) < heat(0.55, 0.198));
        assert_eq!(heat(0.5, 0.5), 0.0);
        assert_eq!(heat(1.0, 0.05), 1.0);
        // A little over is no surplus, and still shows whole.
        let near = painted(&bar(55.0, Some(50.0), Tone::None));
        assert_eq!(near[1], ((0.5, 1.0), (0.55, 0.0), Paint::Level));
    }

    #[test]
    fn what_is_missing_under_an_even_spend_is_hatched() {
        assert_eq!(
            painted(&bar(60.0, Some(70.0), Tone::Bad)),
            [
                ((0.0, 0.0), (0.6, 0.0), Paint::Level),
                ((0.6, 0.0), (0.7, -1.0), Paint::Short),
            ]
        );
        assert_eq!(
            painted(&bar(0.0, Some(58.0), Tone::Bad)),
            [((0.0, 0.0), (0.58, -1.0), Paint::Short)]
        );
        assert_eq!(painted(&bar(17.0, Some(20.0), Tone::None)).len(), 1);
    }

    #[test]
    fn numbers_past_the_ends_stay_on_the_bar() {
        assert_eq!(
            painted(&bar(140.0, Some(100.0), Tone::None)),
            [((0.0, 0.0), (1.0, 0.0), Paint::Level)]
        );
        assert!(painted(&bar(-3.0, Some(-1.0), Tone::Bad)).is_empty());
    }

    #[test]
    fn a_hatch_stays_inside_its_stretch() {
        let round = capsule(40.0, 10.0);
        for strip in strips(40.0, 10.0) {
            let cut = within(&round, |(x, y)| x + y * slant() - strip);
            let cut = within(&cut, |(x, y)| strip + 2.2 - x - y * slant());
            for (x, y) in cut {
                assert!((-0.01..=40.01).contains(&x) && (-0.01..=10.01).contains(&y));
            }
        }
        assert!(within(&[], |_| 1.0).is_empty());
    }

    #[test]
    fn a_screen_reader_hears_what_the_colours_say() {
        assert_eq!(
            spoken(&bar(73.0, Some(58.0), Tone::Warning)),
            "7d: 73% left, resets in 3h, some may expire unused"
        );
        let mut after = bar(100.0, None, Tone::None);
        after.added = Some(38.0);
        assert_eq!(
            spoken(&after),
            "7d: 100% left, 38 points added, resets in 3h"
        );
    }
}

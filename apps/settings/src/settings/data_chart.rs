//! Data usage's chart: the cycle's use by day, added up, from the cycle's
//! first day to its last, with the limit and the warning as lines across
//! it and, once there is a forecast, a dashed line from today to where this
//! pace ends: the cycle's end, or the day it reaches the limit. Red only
//! past the limit. The geometry is worked out in fractions of the chart
//! (`Geometry`), so it is tested without a window; the canvas only draws it.
//!
//! Drawn with GPUI's `PathBuilder`, as Clock's dials are.

use denial_look_gpui::{color, solid};
use gpui::{
    Bounds, Div, FontWeight, Hsla, PathBuilder, Pixels, Point, Window, canvas, div, point,
    prelude::*, px, relative,
};

use super::Settings;
use crate::usage::pace::{self, Cycle, DAY, Phase};

/// Where the dashed line ends, as a share of the chart's width, nearer than
/// which to today the end's label would sit on "Today": the dot alone marks
/// today then.
const CROWDED: f32 = 0.22;
/// How high the chart is, and the size of its labels.
const HEIGHT: f32 = 180.0;
const LABEL: f32 = 12.0;
/// Kept free over the plot for a label, and what one takes over a line.
const ROOM: f32 = 20.0;

/// The chart in shares of its size: x from the cycle's start (0) to its end
/// (1), y from nothing (0) to `top` (1).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Geometry {
    /// The use added up: where counting starts, then each day's end, then
    /// now.
    pub(super) line: Vec<(f32, f32)>,
    pub(super) now: (f32, f32),
    /// The forecast's end and what its label says.
    pub(super) end: Option<((f32, f32), String)>,
    pub(super) limit: Option<f32>,
    pub(super) warning: Option<f32>,
    /// Past the limit: the line is red.
    pub(super) hot: bool,
    /// No limit until the cycle ends: the limit shows dotted, as it was.
    pub(super) paused: bool,
    /// The dot's own label shows ("Today", "Off").
    pub(super) today_label: bool,
}

pub(super) fn geometry(c: &Cycle, now: i64) -> Geometry {
    let span = (c.end - c.start).max(DAY) as f32;
    let x = |t: i64| ((t - c.start) as f32 / span).clamp(0.0, 1.0);
    let p = c.pace(now);
    let forecast = p.ready && !c.phase.at_limit();
    let mut top = c.limit.max(c.total).max(c.warning);
    if forecast {
        let reach = if c.limit > 0 {
            p.projected.min(c.limit + c.limit * 2 / 5)
        } else {
            p.projected
        };
        top = top.max(reach);
    }
    if c.limit == 0 {
        top += top / 10;
    }
    let top = top.max(pace::MB) as f32;
    let y = |bytes: u64| (bytes as f32 / top).min(1.0);
    let counted: u64 = c.days.iter().map(|d| d.1).sum();
    let mut sum = c.total.saturating_sub(counted);
    let mut line = vec![(x(p.since), y(sum))];
    for &(day, bytes) in &c.days {
        sum += bytes;
        line.push((x((day + DAY).min(now)), y(sum)));
    }
    let here = (x(now), y(c.total));
    if line.last().is_some_and(|last| last.0 < here.0) {
        line.push(here);
    }
    let end = forecast.then(|| match p.cross {
        Some(cross) => ((x(cross), y(c.limit)), pace::day(cross)),
        None => ((1.0, y(p.projected)), pace::amount(p.projected)),
    });
    let today_label = end
        .as_ref()
        .is_none_or(|((ex, _), _)| ex - here.0 >= CROWDED);
    Geometry {
        line,
        now: here,
        end,
        limit: (c.limit > 0).then(|| y(c.limit)),
        warning: (c.warning > 0).then(|| y(c.warning)),
        hot: c.phase.at_limit(),
        paused: c.phase == Phase::Overridden,
        today_label,
    }
}

/// The inks the chart is drawn in.
#[derive(Clone, Copy)]
struct Inks {
    line: Hsla,
    area: Hsla,
    limit: Hsla,
    warning: Hsla,
    forecast: Hsla,
    base: Hsla,
}

impl Settings {
    /// The chart, as wide as its island, with its labels and
    /// the cycle's first and last day under it.
    pub(super) fn usage_chart(&self, c: &Cycle, now: i64) -> Div {
        let g = geometry(c, now);
        let palette = &self.look.palette;
        let (ink, quiet) = (solid(palette.foreground), solid(palette.secondary));
        let inks = Inks {
            line: if g.hot { solid(palette.error) } else { ink },
            area: color(palette.foreground, 0.07),
            limit: quiet,
            warning: quiet,
            forecast: quiet,
            base: color(palette.separator, palette.separator_alpha),
        };
        let drawn = g.clone();
        let chart = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| paint(&drawn, bounds, inks, window),
        )
        .absolute()
        .inset_0();
        let at = |share: f32| ROOM + (HEIGHT - ROOM) * (1.0 - share);
        let label = |text: String, ink: Hsla| {
            div()
                .absolute()
                .whitespace_nowrap()
                .text_size(px(LABEL))
                .line_height(px(LABEL * 1.3))
                .text_color(ink)
                .child(text)
        };
        // The lines are named at the side the use and its forecast leave
        // free where they reach up to them.
        let busy = g.end.as_ref().map_or(g.now.0, |((x, _), _)| *x);
        let named = |text: String, top: f32| {
            let label = label(text, quiet).top(px(top));
            if busy < 0.5 {
                label.right_0()
            } else {
                label.left_0()
            }
        };
        // Where a dot's label goes: over the dot, and over a line that would
        // run through the label.
        let over = |share: f32| {
            let lines = [g.warning, g.limit].into_iter().flatten().map(at);
            lines.fold(at(share) - ROOM - 4.0, |top, line| {
                if (top - 2.0..top + ROOM).contains(&line) {
                    line - ROOM
                } else {
                    top
                }
            })
        };
        let mut labels = Vec::new();
        if let Some(limit) = g.limit {
            let text = if g.paused {
                pace::fill_amount("Limit was {limit}", c.limit)
            } else {
                pace::fill_amount("Off at {limit}", c.limit)
            };
            labels.push(named(text, at(limit) - ROOM));
        }
        if let Some(warning) = g.warning {
            // Under its line where the limit's is too near over it.
            let near = g
                .limit
                .is_some_and(|limit| (at(warning) - at(limit)).abs() < ROOM);
            let top = at(warning) + if near { 4.0 } else { -ROOM };
            labels.push(named(pace::fill_amount("Warn at {limit}", c.warning), top));
        }
        if let Some(((ex, ey), text)) = &g.end {
            labels.push(
                label(text.clone(), ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .right(relative(1.0 - ex))
                    .top(px(over(*ey))),
            );
        }
        if g.today_label {
            let text = if c.phase == Phase::Cut {
                "Off"
            } else {
                "Today"
            };
            // A zero-wide box at the dot, its label centred over it.
            labels.push(
                div()
                    .absolute()
                    .left(relative(g.now.0))
                    .top(px(over(g.now.1)))
                    .w(px(0.))
                    .flex()
                    .justify_center()
                    .child(label(denial_look::words::tr(text).to_owned(), quiet).relative()),
            );
        }
        let axis = div()
            .flex()
            .justify_between()
            .text_size(px(LABEL))
            .text_color(quiet)
            .child(pace::day(c.start))
            .child(pace::day(c.last_day()));
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(div().relative().h(px(HEIGHT)).child(chart).children(labels))
            .child(axis)
    }
}

/// Draws `g` into `bounds`, `ROOM` kept free over it for the labels.
fn paint(g: &Geometry, bounds: Bounds<Pixels>, inks: Inks, window: &mut Window) {
    let (left, top) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let at = |(x, y): (f32, f32)| point(px(left + x * w), px(top + ROOM + (h - ROOM) * (1.0 - y)));
    let across = |y: f32| (at((0.0, y)), at((1.0, y)));
    let stroke = |width: f32, path: &dyn Fn(&mut PathBuilder), ink: Hsla, window: &mut Window| {
        let mut builder = PathBuilder::stroke(px(width));
        path(&mut builder);
        if let Ok(path) = builder.build() {
            window.paint_path(path, ink);
        }
    };
    let (from, to) = across(0.0);
    stroke(1.0, &|b| line(b, from, to), inks.base, window);
    if let Some(limit) = g.limit {
        let (from, to) = across(limit);
        if g.paused {
            stroke(1.5, &|b| dashed(b, from, to, 2.0, 4.0), inks.limit, window);
        } else {
            stroke(1.5, &|b| line(b, from, to), inks.limit, window);
        }
    }
    if let Some(warning) = g.warning {
        let (from, to) = across(warning);
        stroke(
            1.0,
            &|b| dashed(b, from, to, 3.0, 4.0),
            inks.warning,
            window,
        );
    }
    if let Some(&first) = g.line.first() {
        let mut area = PathBuilder::fill();
        area.move_to(at((first.0, 0.0)));
        for &p in &g.line {
            area.line_to(at(p));
        }
        area.line_to(at((g.now.0, 0.0)));
        area.close();
        if let Ok(path) = area.build() {
            window.paint_path(path, inks.area);
        }
        stroke(
            2.5,
            &|b| {
                b.move_to(at(first));
                for &p in &g.line[1..] {
                    b.line_to(at(p));
                }
            },
            inks.line,
            window,
        );
    }
    let now = at(g.now);
    if let Some((end, _)) = &g.end {
        let end = at(*end);
        stroke(
            2.0,
            &|b| dashed(b, now, end, 5.0, 5.0),
            inks.forecast,
            window,
        );
        stroke(2.0, &|b| circle(b, end, 4.0), inks.forecast, window);
    }
    let mut dot = PathBuilder::fill();
    circle(&mut dot, now, 5.0);
    if let Ok(path) = dot.build() {
        window.paint_path(path, inks.line);
    }
}

fn line(b: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>) {
    b.move_to(from);
    b.line_to(to);
}

/// Dashes `dash` long with `gap` between, from `from` to `to`.
fn dashed(b: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>, dash: f32, gap: f32) {
    let (dx, dy) = (f32::from(to.x - from.x), f32::from(to.y - from.y));
    let length = (dx * dx + dy * dy).sqrt();
    if length < 0.5 {
        return;
    }
    let (ux, uy) = (dx / length, dy / length);
    let mut at = 0.0;
    while at < length {
        let stop = (at + dash).min(length);
        b.move_to(point(from.x + px(ux * at), from.y + px(uy * at)));
        b.line_to(point(from.x + px(ux * stop), from.y + px(uy * stop)));
        at = stop + gap;
    }
}

fn circle(b: &mut PathBuilder, center: Point<Pixels>, r: f32) {
    let radii = point(px(r), px(r));
    b.move_to(point(center.x + px(r), center.y));
    b.arc_to(
        radii,
        px(0.),
        false,
        true,
        point(center.x - px(r), center.y),
    );
    b.arc_to(
        radii,
        px(0.),
        false,
        true,
        point(center.x + px(r), center.y),
    );
    b.close();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::pace::GB;

    fn cycle(total: u64, phase: Phase) -> Cycle {
        // 30 days from 0; ten days counted, `total` spread over them.
        let days: Vec<(i64, u64)> = (0..10).map(|i| (i * DAY, total / 10)).collect();
        Cycle {
            start: 0,
            end: 30 * DAY,
            total,
            counted: total,
            warning: 8 * GB,
            limit: 10 * GB,
            phase,
            days,
        }
    }

    #[test]
    fn the_line_climbs_from_the_start_to_now() {
        let g = geometry(&cycle(3 * GB, Phase::Ok), 10 * DAY);
        assert_eq!(g.line.first(), Some(&(0.0, 0.0)));
        assert_eq!(g.line.len(), 11);
        assert!((g.now.0 - 1.0 / 3.0).abs() < 1e-4);
        assert!((g.now.1 - 0.3).abs() < 1e-4, "{:?}", g.now);
        // 9 GB by the end: the forecast's end, under the limit.
        let ((ex, ey), label) = g.end.unwrap();
        assert_eq!(ex, 1.0);
        assert!((ey - 0.9).abs() < 1e-3);
        assert_eq!(label, "9 GB");
        assert!(!g.hot);
    }

    #[test]
    fn a_pace_past_the_limit_ends_at_the_limit() {
        let g = geometry(&cycle(6 * GB, Phase::Ok), 10 * DAY);
        let ((ex, ey), _) = g.end.unwrap();
        // 0.6 GB a day reaches 10 GB on day 16.7.
        assert!((ex - 16.666 / 30.0).abs() < 1e-3, "{ex}");
        assert_eq!(Some(ey), g.limit);
    }

    #[test]
    fn past_the_limit_the_line_is_red_and_has_no_forecast() {
        let g = geometry(&cycle(10 * GB, Phase::Cut), 10 * DAY);
        assert!(g.hot);
        assert_eq!(g.end, None);
        assert!(g.today_label);
        let paused = geometry(&cycle(10 * GB, Phase::Overridden), 10 * DAY);
        assert!(paused.paused && !paused.hot);
    }

    #[test]
    fn a_correction_lifts_the_start_of_the_line() {
        let mut c = cycle(3 * GB, Phase::Ok);
        c.total = 4 * GB;
        let g = geometry(&c, 10 * DAY);
        assert!(g.line[0].1 > 0.0);
        assert_eq!(g.line.last().unwrap().1, g.now.1);
    }
}

//! How small and how large a theme's lengths may be drawn. A theme file may
//! give any length the format allows; one out of these bounds is brought to
//! the nearest that keeps a control large enough to hit, its text readable
//! and a dialog's answers on a small phone's screen. The file is not refused.
//!
//! The least a control may measure is 48 for a finger and 24 for a pointer,
//! or Denial's own value where that is smaller. The most is about what the
//! largest theme so far uses.

use std::ops::RangeInclusive;

use crate::theme::{Metric, Theme};
use crate::{FAINT_READS, contrast, lerp_rgb, reads_on};

type Bounds = RangeInclusive<f32>;

/// Text, from the smallest that reads to the largest that leaves a button's
/// name room.
const DISPLAY: Bounds = 16.0..=40.0;
const HEADING: Bounds = 14.0..=26.0;
const TITLE: Bounds = 12.0..=20.0;
const BODY: Bounds = 10.0..=17.0;
const CAPTION: Bounds = 9.0..=16.0;

/// Above and under a row's content, enough to hit it by.
const ROOMY: f32 = 10.0;

fn within(length: &mut f32, bounds: &Bounds) {
    *length = length.clamp(*bounds.start(), *bounds.end());
}

/// The least share of a switch's track that its knob travels, in a theme's own
/// switch. One that travels less gets Denial's share.
const TRAVEL: f32 = 0.4;

/// The width of a switch `height` high on which the knob is seen to move.
fn travels(width: f32, height: f32) -> f32 {
    let own = crate::theme::DENIAL.sizes;
    match width - height >= width * TRAVEL {
        true => width,
        false => height * own.switch_width.touch / own.switch_height.touch,
    }
}

fn both(metric: &mut Metric, bounds: Bounds) {
    within(&mut metric.touch, &bounds);
    within(&mut metric.pointer, &bounds);
}

fn each(metric: &mut Metric, touch: Bounds, pointer: Bounds) {
    within(&mut metric.touch, &touch);
    within(&mut metric.pointer, &pointer);
}

impl Theme {
    /// This theme with every length in its bounds.
    pub(crate) fn bounded(mut self) -> Self {
        let text = &mut self.type_scale;
        both(&mut text.display, DISPLAY);
        both(&mut text.heading, HEADING);
        both(&mut text.title, TITLE);
        both(&mut text.body, BODY);
        both(&mut text.caption, CAPTION);

        let sizes = &mut self.sizes;
        // What a finger or a pointer hits.
        each(&mut sizes.target, 48.0..=64.0, 24.0..=48.0);
        each(&mut sizes.field, 48.0..=64.0, 24.0..=48.0);
        each(&mut sizes.option, 48.0..=64.0, 24.0..=48.0);
        each(&mut sizes.segment, 36.0..=64.0, 24.0..=48.0);
        each(&mut sizes.bar, 48.0..=80.0, 24.0..=64.0);
        each(&mut sizes.slider_hit, 36.0..=64.0, 20.0..=48.0);
        // Back stands in the bar, whole.
        sizes.bar.touch = sizes.bar.touch.max(sizes.target.touch);
        sizes.bar.pointer = sizes.bar.pointer.max(sizes.target.pointer);
        // What is drawn in it.
        both(&mut sizes.glyph, 12.0..=28.0);
        both(&mut sizes.plate, 0.0..=48.0);
        both(&mut sizes.chevron, 8.0..=24.0);
        both(&mut sizes.switch_width, 28.0..=60.0);
        both(&mut sizes.switch_height, 16.0..=32.0);
        both(&mut sizes.knob, 10.0..=28.0);
        both(&mut sizes.rail, 2.0..=28.0);
        both(&mut sizes.thumb, 2.0..=28.0);
        both(&mut sizes.dot, 8.0..=24.0);
        // The knob stays in its track.
        sizes.knob.touch = sizes.knob.touch.min(sizes.switch_height.touch);
        sizes.knob.pointer = sizes.knob.pointer.min(sizes.switch_height.pointer);
        let (width, height) = (&mut sizes.switch_width, sizes.switch_height);
        width.touch = travels(width.touch, height.touch);
        width.pointer = travels(width.pointer, height.pointer);

        let space = &mut self.space;
        both(&mut space.gutter, 0.0..=24.0);
        both(&mut space.edge, 0.0..=24.0);
        both(&mut space.edge_tight, 0.0..=24.0);
        both(&mut space.group_gap, 0.0..=32.0);
        both(&mut space.inset, 4.0..=24.0);
        both(&mut space.inset_y, 0.0..=24.0);
        both(&mut space.label_above, 0.0..=40.0);
        both(&mut space.label_below, 0.0..=16.0);
        both(&mut space.page_top, 0.0..=24.0);
        both(&mut space.gap_glyph, 0.0..=20.0);
        both(&mut space.gap_line, 0.0..=8.0);
        both(&mut space.gap_control, 0.0..=16.0);
        both(&mut space.panel_pad, 0.0..=16.0);
        both(&mut space.highlight, 0.0..=8.0);
        both(&mut space.row_floor, 0.0..=80.0);
        // A row whose content has hardly any room is as high as a control.
        let floor = &mut space.row_floor;
        if space.inset_y.touch < ROOMY {
            floor.touch = floor.touch.max(48.0);
        }
        if space.inset_y.pointer < ROOMY {
            floor.pointer = floor.pointer.max(24.0);
        }

        let radii = &mut self.radii;
        within(&mut radii.base, &(0.0..=32.0));
        within(&mut radii.group_inset, &(0.0..=24.0));
        within(&mut radii.min, &(0.0..=16.0));

        let elevation = &mut self.elevation;
        within(&mut elevation.hairline, &(0.0..=3.0));
        both(&mut elevation.floating.offset, 0.0..=24.0);
        both(&mut elevation.floating.blur, 0.0..=48.0);
        both(&mut self.picture_mark.disc, 12.0..=40.0);
        // What rises in starts on the screen.
        within(&mut self.timing.launch_rise, &(0.0..=48.0));
        within(&mut self.timing.arrive_rise, &(0.0..=48.0));
        self.states.disabled = self.faint_that_reads();
        self
    }

    /// The opacity of what cannot be used: the theme's own, or as much more as
    /// leaves its words and its fill apart. A whole button fades, so both do.
    fn faint_that_reads(&self) -> f32 {
        let reads = |faint: f32| {
            [&self.dark, &self.light].into_iter().all(|palette| {
                let (rgb, alpha) = self.states.control.resolve(palette, palette.foreground);
                [palette.canvas, palette.raised, palette.panel].iter().all(|&under| {
                    let fill = lerp_rgb(under, rgb, alpha);
                    let ink = reads_on(palette.foreground, &[fill]);
                    let painted = |colour| lerp_rgb(under, colour, faint);
                    let on_fill = contrast(painted(ink), painted(fill)) >= FAINT_READS;
                    let words = [palette.foreground, palette.tertiary];
                    let bare = |&word| contrast(painted(word), under) >= FAINT_READS;
                    on_fill && words.iter().all(bare)
                })
            })
        };
        let mut faint = self.states.disabled;
        while faint < 1.0 && !reads(faint) {
            faint = (faint + 0.02).min(1.0);
        }
        faint
    }
}

/// For the tests of what is drawn: Denial's own theme, a file's that gives
/// every length as nothing, one with each at its most, and one for each length
/// that is alone at either end, where its bounds leave a difference. With the
/// name of what each does.
#[doc(hidden)]
pub fn themes_of_every_length() -> Vec<(String, &'static Theme)> {
    use serde_json::json;
    let most = 10_000.0;
    let mut themes = vec![
        ("Denial's".to_owned(), &crate::theme::DENIAL),
        ("none".to_owned(), theme_at_every_length(0.0)),
        ("the most".to_owned(), theme_at_every_length(most)),
    ];
    let section = crate::theme_file::apps_section(&crate::theme::DENIAL);
    let plain = of_apps(json!({"parts": {"roles": true}}));
    for (part, ends) in [
        ("sizes", [0.0, most]),
        ("space", [0.0, most]),
        ("typeScale", [1.0, 200.0]),
    ] {
        let keys = section[part].as_object().into_iter().flat_map(|part| part.keys());
        for (key, end) in keys.flat_map(|key| ends.map(|end| (key, end))) {
            let theme = of_apps(json!({"parts": {"roles": true}, part: {key: end}}));
            if theme != plain && themes.iter().all(|(_, other)| *other != theme) {
                themes.push((format!("{part}.{key} at {end}"), theme));
            }
        }
    }
    themes
}

fn of_apps(apps: serde_json::Value) -> &'static Theme {
    let file = serde_json::json!({"format": 1, "id": "lengths", "apps": apps}).to_string();
    let parsed = crate::theme_file::ThemeFile::parse("lengths", file.as_bytes());
    let theme = parsed.ok().and_then(|file| file.apps);
    theme.map_or(&crate::theme::DENIAL, crate::theme_file::ThemeFile::leak)
}

/// For the tests of what is drawn: the theme of a file that gives every length,
/// and every text size, as `length`, or the nearest the format has.
#[doc(hidden)]
pub fn theme_at_every_length(length: f64) -> &'static Theme {
    use serde_json::{Value, json};
    let section = crate::theme_file::apps_section(&crate::theme::DENIAL);
    let fields = |part: &str, value: f64| -> Value {
        let keys = section[part].as_object().into_iter().flat_map(|part| part.keys());
        keys.map(|key| (key.clone(), json!(value))).collect()
    };
    let apps = json!({
        "sizes": fields("sizes", length),
        "space": fields("space", length),
        "typeScale": fields("typeScale", length.clamp(1.0, 200.0)),
        "radii": {"base": length, "groupInset": length, "min": length},
        "elevation": {"hairline": length, "floating": {"offset": length, "blur": length}},
        "timing": {"launchRise": length, "arriveRise": length},
        "parts": {"roles": true},
    });
    of_apps(apps)
}

#[cfg(test)]
#[path = "bounds_tests.rs"]
mod tests;

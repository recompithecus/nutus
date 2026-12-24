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
        self
    }
}

#[cfg(test)]
#[path = "bounds_tests.rs"]
mod tests;

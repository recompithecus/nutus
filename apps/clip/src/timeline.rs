//! The timeline's geometry and words: the lane is the whole recording at
//! every size, a press in a handle's reach takes the handle, and timed
//! marks show as bars in up to three rows. Pure; `ui/track.rs` draws it.

use crate::model::{MIN_CLIP, Span};
use crate::plan::{TL_EAR, TL_GRAB_IN};

/// A mark's handle snaps to the playhead within this, u.
pub const SNAP_U: f32 = 6.0;
/// A mark shows for at least this long.
pub const MIN_SPAN: f64 = 0.1;

/// The lane: where the recording's start is, and its width, u.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lane {
    pub x: f32,
    pub w: f32,
    /// The recording's length, seconds.
    pub length: f64,
}

/// What a press on the track takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grab {
    Start,
    End,
    Playhead,
}

impl Lane {
    pub fn x_of(&self, t: f64) -> f32 {
        self.x + (t / self.length.max(1e-9)).clamp(0.0, 1.0) as f32 * self.w
    }

    pub fn t_of(&self, x: f32) -> f64 {
        ((x - self.x) / self.w.max(1e-6)).clamp(0.0, 1.0) as f64 * self.length
    }

    /// Seconds a u.
    pub fn per_u(&self) -> f64 {
        self.length / self.w.max(1e-6) as f64
    }

    /// What a press at `x` takes when the handles stand at `span`: a
    /// handle within its reach (28 u outward, 20 u inward), the nearer one
    /// where both reach; else the playhead.
    pub fn grab_at(&self, span: Span, x: f32) -> Grab {
        let (a, b) = (self.x_of(span[0]), self.x_of(span[1]));
        let start = x >= a - TL_EAR && x <= a + TL_GRAB_IN;
        let end = x >= b - TL_GRAB_IN && x <= b + TL_EAR;
        match (start, end) {
            (true, true) => {
                if (x - a).abs() <= (x - b).abs() {
                    Grab::Start
                } else {
                    Grab::End
                }
            }
            (true, false) => Grab::Start,
            (false, true) => Grab::End,
            (false, false) => Grab::Playhead,
        }
    }
}

/// `span` with the grabbed handle moved to `t`: inside `bounds`, keeping
/// `min` between the handles, and on `snap` when within `near` of it.
pub fn drag_span(span: Span, grab: Grab, t: f64, bounds: Span, min: f64, snap: Option<(f64, f64)>) -> Span {
    let t = match snap {
        Some((to, near)) if (t - to).abs() <= near => to,
        _ => t,
    };
    let min = min.min(bounds[1] - bounds[0]);
    match grab {
        Grab::Start => [t.clamp(bounds[0], span[1] - min), span[1]],
        Grab::End => [span[0], t.clamp(span[0] + min, bounds[1])],
        Grab::Playhead => span,
    }
}

/// The trim with a handle moved to `t` in a recording `length` long.
pub fn drag_trim(span: Span, grab: Grab, t: f64, length: f64) -> Span {
    drag_span(span, grab, t, [0.0, length], MIN_CLIP, None)
}

/// A row for each timed mark's bar, the oldest lowest: the first row that
/// is free at the mark's start; the fourth overlapping bar shares the third.
pub fn bar_rows(spans: &[Span]) -> Vec<usize> {
    let mut ends: Vec<f64> = Vec::new();
    spans
        .iter()
        .map(|span| {
            let row = ends.iter().position(|end| *end <= span[0]).unwrap_or(ends.len().min(2));
            if row == ends.len() {
                ends.push(span[1]);
            } else {
                ends[row] = span[1];
            }
            row
        })
        .collect()
}

/// A time as the readout says it: `0:07`, `1:02:03`.
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).floor() as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// A time with tenths, for a handle's chip: `0:07.3`.
pub fn clock_tenths(seconds: f64) -> String {
    let tenths = (seconds.max(0.0) * 10.0).round() as u64;
    format!("{}.{}", clock(tenths as f64 / 10.0), tenths % 10)
}

/// The readout: the playhead and the length of the saved clip, whose 0:00
/// is the trim's start; or a selected mark's range.
pub fn readout(playhead: f64, kept: Span, range: Option<Option<Span>>) -> (String, String) {
    match range {
        None => (clock(playhead - kept[0]), format!("/ {}", clock(kept[1] - kept[0]))),
        Some(None) => ("Whole clip".into(), String::new()),
        Some(Some([a, b])) => (format!("{} to {}", clock(a - kept[0]), clock(b - kept[0])), String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANE: Lane = Lane { x: 100.0, w: 340.0, length: 14.0 };

    #[test]
    fn the_whole_lane_is_the_whole_recording() {
        assert_eq!(LANE.x_of(0.0), 100.0);
        assert_eq!(LANE.x_of(14.0), 440.0);
        assert_eq!(LANE.x_of(7.0), 270.0);
        assert!((LANE.t_of(270.0) - 7.0).abs() < 1e-6);
        assert_eq!(LANE.t_of(50.0), 0.0);
        assert_eq!(LANE.t_of(999.0), 14.0);
        // The same motion means the same share at any width.
        let narrow = Lane { x: 0.0, w: 95.0, length: 14.0 };
        assert!((narrow.t_of(47.5) - 7.0).abs() < 1e-6);
    }

    #[test]
    fn a_handle_has_a_48_u_target_28_outward_and_20_inward() {
        let span = [0.0, 14.0];
        assert_eq!(LANE.grab_at(span, 72.0), Grab::Start);
        assert_eq!(LANE.grab_at(span, 120.0), Grab::Start);
        assert_eq!(LANE.grab_at(span, 121.0), Grab::Playhead);
        assert_eq!(LANE.grab_at(span, 419.0), Grab::Playhead);
        assert_eq!(LANE.grab_at(span, 420.0), Grab::End);
        assert_eq!(LANE.grab_at(span, 468.0), Grab::End);
    }

    #[test]
    fn where_two_reaches_overlap_the_nearer_handle_takes_the_press() {
        // The shortest trim: 0.5 s is 12 u here.
        let span = [7.0, 7.5];
        let (a, b) = (LANE.x_of(7.0), LANE.x_of(7.5));
        assert_eq!(LANE.grab_at(span, a + 2.0), Grab::Start);
        assert_eq!(LANE.grab_at(span, b - 2.0), Grab::End);
        assert_eq!(LANE.grab_at(span, a - 20.0), Grab::Start);
        assert_eq!(LANE.grab_at(span, b + 20.0), Grab::End);
    }

    #[test]
    fn the_clip_keeps_half_a_second_and_a_mark_a_tenth() {
        assert_eq!(drag_trim([2.0, 9.0], Grab::Start, 8.9, 14.0), [8.5, 9.0]);
        assert_eq!(drag_trim([2.0, 9.0], Grab::End, 0.0, 14.0), [2.0, 2.5]);
        assert_eq!(drag_trim([2.0, 9.0], Grab::End, 99.0, 14.0), [2.0, 14.0]);
        assert_eq!(drag_span([3.0, 6.0], Grab::Start, 5.99, [1.0, 9.0], MIN_SPAN, None), [5.9, 6.0]);
        assert_eq!(drag_span([3.0, 6.0], Grab::Start, 0.0, [1.0, 9.0], MIN_SPAN, None), [1.0, 6.0]);
    }

    #[test]
    fn a_mark_s_handle_snaps_to_the_playhead_within_6_u() {
        let near = SNAP_U as f64 * LANE.per_u();
        let snap = Some((4.0, near));
        assert_eq!(drag_span([3.0, 6.0], Grab::Start, 4.2, [0.0, 14.0], MIN_SPAN, snap), [4.0, 6.0]);
        assert_eq!(drag_span([3.0, 6.0], Grab::Start, 4.3, [0.0, 14.0], MIN_SPAN, snap), [4.3, 6.0]);
    }

    #[test]
    fn bars_take_up_to_three_rows_and_the_fourth_shares_the_third() {
        assert_eq!(bar_rows(&[[1.0, 2.0], [3.0, 4.0]]), [0, 0]);
        assert_eq!(bar_rows(&[[1.0, 5.0], [2.0, 6.0], [3.0, 7.0], [4.0, 8.0]]), [0, 1, 2, 2]);
        assert_eq!(bar_rows(&[[1.0, 5.0], [2.0, 6.0], [5.0, 7.0]]), [0, 1, 0]);
    }

    #[test]
    fn the_readout_counts_from_the_trim_s_start() {
        assert_eq!(readout(4.2, [0.0, 14.0], None), ("0:04".into(), "/ 0:14".into()));
        assert_eq!(readout(4.2, [2.0, 9.0], None), ("0:02".into(), "/ 0:07".into()));
        assert_eq!(readout(0.0, [0.0, 14.0], Some(Some([3.0, 6.0]))).0, "0:03 to 0:06");
        assert_eq!(readout(0.0, [0.0, 14.0], Some(None)).0, "Whole clip");
        assert_eq!(clock(3723.0), "1:02:03");
        assert_eq!(clock_tenths(7.26), "0:07.3");
    }
}

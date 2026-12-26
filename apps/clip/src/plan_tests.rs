//! The mock-up's boundary tests (`plan.test.mjs`, clip-mock c7f54ad): one
//! unit either side of every threshold, the invariants over every size, and
//! the ladder of the brief.

use super::*;
use Item::*;
use denial_markup_kit::view::{FitMode, FitOptions, fit_image};

const TYPING: State = State { editing_text: true, timeline_open: false };
const OPEN: State = State { editing_text: false, timeline_open: true };

fn at(w: f32, h: f32, state: State) -> ClipPlan {
    plan(w, h, state, &K::default())
}

fn p(w: f32, h: f32) -> ClipPlan {
    at(w, h, State::default())
}

fn ids(c: &ClipPlan) -> Vec<Item> {
    c.plan.inline().collect()
}

fn lane(c: &ClipPlan) -> f32 {
    c.lane().map_or(0.0, |lane| lane.w)
}

fn sizes(step_w: usize, step_h: usize) -> impl Iterator<Item = (f32, f32)> {
    (160..=1600).step_by(step_w).flat_map(move |w| (90..=1300).step_by(step_h).map(move |h| (w as f32, h as f32)))
}

// ---- Markup's boundaries that carry over ------------------------------

#[test]
fn rails_and_bars_meet_at_w_over_h_1() {
    assert_eq!(p(400.0, 401.0).plan.mode, Mode::Bars);
    assert_eq!(p(400.0, 400.0).plan.mode, Mode::Rails);
    assert_eq!(p(401.0, 400.0).plan.mode, Mode::Rails);
}

#[test]
fn top_bar_space_yields_at_388_sound_and_share_leave_at_356_crop_second() {
    assert_eq!(p(388.0, 1123.0).plan.sep, 8.0);
    assert_eq!(p(387.0, 1123.0).plan.sep, 0.0);
    assert!(p(356.0, 1123.0).plan.more.is_empty());
    assert_eq!(p(355.0, 1123.0).plan.more, [Sound, Share]);
    assert!(p(355.0, 1123.0).plan.has(More));
    let k = K::default();
    assert_eq!(pack_top_with(288.0, &k, [Sound, Share]).more, [Sound, Share]);
    assert_eq!(pack_top_with(287.0, &k, [Sound, Share]).more, [Crop, Sound, Share]);
}

#[test]
fn inline_swatches_in_bars_from_w_500_and_in_rails_from_h_500() {
    assert_eq!(p(500.0, 1123.0).plan.options, Options::Full);
    assert_eq!(p(499.0, 1123.0).plan.options, Options::Short);
    assert_eq!(p(1400.0, 500.0).plan.options, Options::Full);
    assert_eq!(p(1400.0, 499.0).plan.options, Options::Short);
}

#[test]
fn rails_at_h_290_yield_output_at_848_options_at_706_crop_at_524() {
    assert!(p(848.0, 290.0).plan.has(Sound));
    assert_eq!(p(847.0, 290.0).plan.more, [Sound, Share]);
    assert_eq!(p(706.0, 290.0).plan.options, Options::Short);
    assert_eq!(p(705.0, 290.0).plan.options, Options::Popover);
    assert!(p(705.0, 290.0).plan.has(Style) && p(705.0, 290.0).plan.has(Crop));
    assert!(p(524.0, 290.0).plan.has(Crop));
    assert_eq!(p(523.0, 290.0).plan.more[0], Crop);
    let tight = p(400.0, 290.0);
    assert_eq!(tight.plan.more_tools, [Marker, Redact, Box]);
    assert!(tight.plan.has(Pen));
}

#[test]
fn names_show_in_a_bar_from_344_and_in_a_rail_from_742_at_h_290() {
    assert!(p(344.0, 1123.0).plan.labels);
    assert!(!p(343.0, 1123.0).plan.labels);
    assert!(p(742.0, 290.0).plan.labels);
    assert!(!p(741.0, 290.0).plan.labels);
    assert_eq!(p(742.0, 290.0).plan.more, p(741.0, 290.0).plan.more);
}

#[test]
fn a_name_never_costs_a_control_its_place() {
    let never = K { labels: Labels::Never, ..K::default() };
    for (w, h) in sizes(9, 13) {
        let (a, b) = (p(w, h), plan(w, h, State::default(), &never));
        assert_eq!(ids(&a), ids(&b), "inline at {w}x{h}");
        assert_eq!((&a.plan.more, &a.plan.more_tools, a.plan.options), (&b.plan.more, &b.plan.more_tools, b.plan.options), "overflow at {w}x{h}");
        assert!(!b.plan.labels);
    }
}

// ---- the timeline --------------------------------------------------------

#[test]
fn bars_have_four_rows_from_748_three_from_565_timeline_and_one_bar_from_383() {
    assert_eq!(p(540.0, 748.0).rows, Some(Rows::Four));
    assert_eq!(p(540.0, 747.0).rows, Some(Rows::Three));
    assert!(p(540.0, 747.0).plan.has(Style) && !p(540.0, 748.0).plan.has(Style));
    assert_eq!(p(360.0, 565.0).rows, Some(Rows::Three));
    assert_eq!(p(360.0, 564.0).rows, Some(Rows::TimelineOne));
    assert_eq!(p(360.0, 383.0).rows, Some(Rows::TimelineOne));
    assert_eq!(p(360.0, 382.0).rows, Some(Rows::One));
}

#[test]
fn the_timeline_never_yields_before_the_options_row() {
    for h in (383..=1300).step_by(7) {
        let c = p(360.0, h as f32);
        assert_eq!(c.timeline, TimelineAt::Row, "h {h}");
        assert!(c.plan.has(Play) && c.plan.has(Track), "h {h}");
    }
}

#[test]
fn rails_keep_the_timeline_bar_under_the_canvas_from_h_183() {
    assert!((timeline_floor(&K::default()) - 182.35).abs() < 0.01);
    let (a, b) = (p(900.0, 183.0), p(900.0, 182.0));
    assert_eq!(a.plan.mode, Mode::Rails);
    assert_eq!(a.timeline, TimelineAt::Under);
    assert_eq!(b.rows, Some(Rows::One));
    assert_eq!(b.timeline, TimelineAt::Inline);
    // Under the canvas, between the rails: inside the canvas's span, below it.
    for (w, h) in [(1195.0, 469.0), (796.0, 290.0), (1280.0, 771.0), (889.0, 622.0), (640.0, 385.0), (1067.0, 231.0)] {
        let c = p(w, h);
        let g = c.plan.group(GroupId::Timeline).expect("a timeline group").rect;
        let canvas = c.plan.canvas;
        assert_eq!(c.timeline, TimelineAt::Under, "{w}x{h}");
        assert!(g.x >= canvas.x && g.right() <= canvas.right() + 0.01, "{w}x{h} span");
        assert!(g.y >= canvas.bottom() - 0.01, "{w}x{h} below the canvas");
    }
}

#[test]
fn the_one_bar_holds_the_track_from_604_a_timeline_button_from_308_then_more() {
    assert_eq!(p(604.0, 160.0).timeline, TimelineAt::Inline);
    assert!(lane(&p(604.0, 160.0)) >= TRACK_MIN);
    assert_eq!(p(603.0, 160.0).timeline, TimelineAt::Button);
    assert!(p(603.0, 160.0).plan.has(TimeToggle));
    assert_eq!(p(308.0, 160.0).timeline, TimelineAt::Button);
    assert_eq!(p(307.0, 160.0).timeline, TimelineAt::More);
    assert_eq!(p(307.0, 160.0).plan.more[0], Item::Timeline);
    // Leaving order in the one bar: Style, the tool, then Timeline.
    assert_eq!(p(360.0, 160.0).plan.more, [Style, Crop, Sound, Share]);
    assert_eq!(p(320.0, 160.0).plan.more, [Tools, Style, Crop, Sound, Share]);
    assert_eq!(p(267.0, 356.0).plan.more, [Item::Timeline, Tools, Style, Crop, Sound, Share]);
    assert_eq!(ids(&p(267.0, 356.0)), [Close, Undo, Redo, More, Done]);
}

#[test]
fn the_timeline_button_swaps_the_bar_for_play_and_the_track() {
    for (w, h) in [(267.0, 356.0), (500.0, 160.0), (320.0, 160.0)] {
        let c = at(w, h, OPEN);
        assert_eq!(c.timeline, TimelineAt::Open, "{w}x{h}");
        assert_eq!(ids(&c)[..3], [TimeToggle, Play, Track], "{w}x{h}");
    }
    // Where the track has a place of its own, the flag changes nothing.
    assert_eq!(ids(&at(540.0, 1123.0, OPEN)), ids(&p(540.0, 1123.0)));
    assert_eq!(ids(&at(1067.0, 160.0, OPEN)), ids(&p(1067.0, 160.0)));
}

#[test]
fn a_handle_keeps_a_48_u_target_at_both_ends_of_the_clip() {
    assert_eq!(TL_EAR + TL_GRAB_IN, K::default().btn);
    for (w, h, state) in [
        (540.0, 1123.0, State::default()),
        (360.0, 726.0, State::default()),
        (796.0, 290.0, State::default()),
        (796.0, 92.0, TYPING),
        (1280.0, 771.0, State::default()),
        (267.0, 356.0, OPEN),
        (1067.0, 160.0, State::default()),
    ] {
        let c = at(w, h, state);
        let track = c.plan.rect_of(Track).expect("a track");
        let lane = c.lane().expect("a lane");
        assert_eq!(lane.x - track.x, TL_EAR, "{w}x{h} left ear");
        assert!((track.right() - lane.right() - TL_EAR).abs() < 0.01, "{w}x{h} right ear");
        assert!(track.h >= 48.0);
    }
}

#[test]
fn the_readout_yields_before_the_lane() {
    assert!(p(344.0, 1123.0).readout);
    assert!(!p(343.0, 1123.0).readout);
    assert!(lane(&p(343.0, 1123.0)) > lane(&p(344.0, 1123.0)));
    for w in (200..=1600).step_by(11) {
        for h in [160.0, 290.0, 469.0, 726.0, 1123.0] {
            let c = p(w as f32, h);
            if c.readout {
                assert!(lane(&c) >= TRACK_MIN, "{w}x{h}");
            }
            assert_eq!(c.plan.has(Time), c.readout && c.plan.has(Track), "{w}x{h}");
        }
    }
}

#[test]
fn typing_keeps_the_timeline_where_the_share_pays() {
    // Bars: text bar always; the top bar from h = 383; the timeline from 565.
    assert_eq!(at(360.0, 382.0, TYPING).rows, Some(Rows::Text));
    assert_eq!(at(360.0, 383.0, TYPING).rows, Some(Rows::TopText));
    assert_eq!(at(360.0, 564.0, TYPING).rows, Some(Rows::TopText));
    assert_eq!(at(360.0, 565.0, TYPING).rows, Some(Rows::TopTimelineText));
    assert_eq!(at(540.0, 829.0, TYPING).timeline, TimelineAt::Row);
    // A wide band with height: the bar under the canvas.
    assert_eq!(at(1195.0, 271.0, TYPING).timeline, TimelineAt::Under);
    assert_eq!(at(1195.0, 183.0, TYPING).timeline, TimelineAt::Under);
    // A short band: a group at the band's tool-side end while the canvas keeps 240 u.
    let d = at(796.0, 92.0, TYPING);
    assert_eq!(d.timeline, TimelineAt::End);
    assert!(!d.plan.keep_actions);
    assert_eq!(d.plan.canvas.w.round(), 298.0);
    assert!(lane(&d) >= TRACK_MIN);
    assert_eq!(at(738.0, 92.0, TYPING).timeline, TimelineAt::End);
    assert_eq!(at(737.0, 92.0, TYPING).timeline, TimelineAt::None);
    assert!(at(737.0, 92.0, TYPING).plan.canvas.w >= 240.0);
}

// ---- invariants over every size --------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Cap {
    Item(Item),
    Options,
    Timeline,
}

/// Is a capability inline or one tap away?
fn reachable(c: &ClipPlan, cap: Cap) -> bool {
    let plan = &c.plan;
    match cap {
        Cap::Timeline => plan.has(Track) || plan.has(TimeToggle) || plan.more.contains(&Item::Timeline),
        Cap::Options => plan.group(GroupId::Options).is_some() || plan.has(Style) || plan.more.contains(&Style),
        Cap::Item(item) => {
            plan.has(item)
                || plan.more.contains(&item)
                || plan.more_tools.contains(&item)
                || (item.is_tool() && (plan.has(Tool) || plan.more.contains(&Tools)))
        }
    }
}

#[test]
fn every_capability_stays_inline_or_one_tap_away() {
    let caps: Vec<Cap> = [Close, Done, Undo, Redo, Crop, Sound, Share, Pen, Marker, Arrow, Box, Text, Redact]
        .into_iter()
        .map(Cap::Item)
        .chain([Cap::Options, Cap::Timeline])
        .collect();
    for (w, h) in sizes(7, 11) {
        for state in [State::default(), OPEN] {
            let c = at(w, h, state);
            if c.timeline == TimelineAt::Open {
                assert!(c.plan.has(TimeToggle) && c.plan.has(Play) && c.plan.has(Track));
                continue;
            }
            // The bar scrolls there; the ladder flags it.
            if c.plan.below_floor {
                continue;
            }
            for cap in &caps {
                assert!(reachable(&c, *cap), "{cap:?} unreachable at {w}x{h}");
            }
            if !c.plan.more.is_empty() {
                assert!(c.plan.has(More), "More missing at {w}x{h}");
            }
            if !c.plan.more_tools.is_empty() {
                assert!(c.plan.has(MoreTools), "More tools missing at {w}x{h}");
            }
        }
    }
}

#[test]
fn groups_never_split_and_pen_never_leaves_a_tool_bar() {
    for (w, h) in sizes(7, 11) {
        for state in [State::default(), TYPING] {
            let c = at(w, h, state);
            let plan = &c.plan;
            assert_eq!(plan.has(Undo), plan.has(Redo), "undo/redo split at {w}x{h}");
            assert_eq!(plan.has(Sound), plan.has(Share), "sound/share split at {w}x{h}");
            assert_eq!(plan.more.contains(&Sound), plan.more.contains(&Share), "more split at {w}x{h}");
            assert_eq!(plan.has(Play), plan.has(Track), "play/track split at {w}x{h}");
            if !state.editing_text && plan.group(GroupId::Tools).is_some() {
                assert!(plan.has(Pen), "pen left at {w}x{h}");
            }
        }
    }
}

#[test]
fn no_control_overlaps_leaves_the_container_or_covers_the_canvas() {
    let hit = |a: &Rect, b: &Rect| a.x < b.right() - 0.01 && b.x < a.right() - 0.01 && a.y < b.bottom() - 0.01 && b.y < a.bottom() - 0.01;
    for (w, h) in sizes(9, 13) {
        for state in [State::default(), TYPING, OPEN] {
            let c = at(w, h, state);
            let plan = &c.plan;
            if plan.below_floor {
                continue;
            }
            let list: Vec<&Placed> = plan.groups.iter().flat_map(|group| group.items.iter()).collect();
            let at = format!("{w}x{h} {state:?}");
            for (i, a) in list.iter().enumerate() {
                let r = &a.rect;
                assert!(r.x >= -0.01 && r.y >= -0.01 && r.right() <= w + 0.01 && r.bottom() <= h + 0.01, "{:?} outside at {at}", a.item);
                assert!(r.w >= 48.0 - 0.01 && r.h >= 48.0 - 0.01, "{:?} under 48 u at {at}", a.item);
                for b in &list[i + 1..] {
                    assert!(!hit(r, &b.rect), "{:?} overlaps {:?} at {at}", a.item, b.item);
                }
            }
            for (i, group) in plan.groups.iter().enumerate() {
                if plan.canvas.w > 0.0 && plan.canvas.h > 0.0 {
                    assert!(!hit(&group.rect, &plan.canvas), "{:?} covers the canvas at {at}", group.id);
                }
                for other in &plan.groups[i + 1..] {
                    assert!(!hit(&group.rect, &other.rect), "{:?} overlaps {:?} at {at}", group.id, other.id);
                }
            }
        }
    }
}

#[test]
fn chrome_keeps_to_its_share_wherever_the_full_structures_stand() {
    for (w, h) in sizes(9, 13) {
        let c = p(w, h);
        // The floor structure is flagged, not capped.
        if c.rows == Some(Rows::One) || c.plan.below_floor {
            continue;
        }
        assert!(c.plan.share() <= 0.34 + 1e-3, "share {} at {w}x{h}", c.plan.share());
        if c.plan.mode == Mode::Rails {
            assert!((56.0 + 6.0) / h <= 0.34 + 1e-3, "timeline bar share at {w}x{h}");
        }
    }
}

// ---- the ladder (DIRECTION.md §3) --------------------------------------------

#[test]
fn ladder_rows_keep_their_structure_and_canvas_sizes() {
    let none = State::default();
    let rows = [
        ("P", 540.0, 1123.0, none, 528.0, 869.0, Mode::Bars, TimelineAt::Row),
        ("PL", 1195.0, 469.0, none, 997.0, 407.0, Mode::Rails, TimelineAt::Under),
        ("PK", 540.0, 829.0, TYPING, 528.0, 637.0, Mode::Bars, TimelineAt::Row),
        ("PLK", 1195.0, 271.0, TYPING, 1017.0, 209.0, Mode::Rails, TimelineAt::Under),
        ("A", 360.0, 726.0, none, 348.0, 534.0, Mode::Bars, TimelineAt::Row),
        ("B", 796.0, 290.0, none, 544.0, 228.0, Mode::Rails, TimelineAt::Under),
        ("C", 360.0, 476.0, TYPING, 348.0, 346.0, Mode::Bars, TimelineAt::None),
        ("D", 796.0, 92.0, TYPING, 298.0, 92.0, Mode::Rails, TimelineAt::End),
        ("E", 1280.0, 771.0, none, 1082.0, 709.0, Mode::Rails, TimelineAt::Under),
        ("E2", 889.0, 622.0, none, 691.0, 560.0, Mode::Rails, TimelineAt::Under),
        ("F", 640.0, 771.0, none, 628.0, 517.0, Mode::Bars, TimelineAt::Row),
        ("G", 320.0, 771.0, none, 308.0, 517.0, Mode::Bars, TimelineAt::Row),
        ("G2", 640.0, 385.0, none, 442.0, 323.0, Mode::Rails, TimelineAt::Under),
        ("H", 267.0, 356.0, none, 255.0, 288.0, Mode::Bars, TimelineAt::More),
        ("I", 1067.0, 231.0, none, 719.0, 169.0, Mode::Rails, TimelineAt::Under),
        ("J", 1067.0, 160.0, none, 1055.0, 92.0, Mode::Bars, TimelineAt::Inline),
        ("K", 500.0, 160.0, none, 488.0, 92.0, Mode::Bars, TimelineAt::Button),
    ];
    for (name, w, h, state, cw, ch, mode, timeline) in rows {
        let c = at(w, h, state);
        assert_eq!(c.plan.mode, mode, "{name}");
        assert_eq!(c.timeline, timeline, "{name} timeline");
        assert_eq!(c.plan.canvas.w.round(), cw, "{name} canvas w");
        assert_eq!(c.plan.canvas.h.round(), ch, "{name} canvas h");
    }
    let phone = p(540.0, 1123.0);
    assert_eq!((phone.plan.options, phone.plan.labels, phone.readout, phone.plan.more.len()), (Options::Full, true, true, 0));
    assert_eq!(lane(&phone), 340.0);
    let tight = p(360.0, 726.0);
    assert_eq!((tight.plan.options, tight.plan.labels, tight.readout, tight.plan.sep, tight.plan.more.len()), (Options::Popover, false, true, 0.0, 0));
    assert_eq!(lane(&tight), 160.0);
    assert_eq!(p(796.0, 290.0).plan.more, [Sound, Share]);
    assert_eq!(p(320.0, 771.0).plan.more, [Sound, Share]);
}

/// The phone today: a 1216×2688 output at scale 2 with `apps.scale` 1.25.
/// Denial scales a window by the apps scale, so the window is 486×1075 lp,
/// and an app's unit is 0.9 of those (`denial_look::APP_ZOOM`): 540×1194 u,
/// the brief's 540×1123 u once the status strip and the gesture zone are
/// off. Inferred from `denial_look::app_zoom`, not measured on the phone.
/// Should the apps scale ever not reach a window, the same screen would be
/// 432 u wide: that size holds too.
#[test]
fn a_phone_whose_apps_scale_did_not_reach_the_window_keeps_four_rows() {
    let c = p(432.0, 893.0);
    assert_eq!(c.rows, Some(Rows::Four));
    assert_eq!(c.timeline, TimelineAt::Row);
    assert_eq!((c.plan.options, c.plan.labels, c.readout), (Options::Short, true, true));
    assert!(c.plan.more.is_empty() && c.plan.more_tools.is_empty());
    assert_eq!(lane(&c), 232.0);
    assert_eq!((c.plan.canvas.w, c.plan.canvas.h.round()), (420.0, 639.0));
    // Landscape there.
    let wide = p(956.0, 402.0);
    assert_eq!((wide.plan.mode, wide.timeline), (Mode::Rails, TimelineAt::Under));
    assert!(wide.plan.has(Sound) && wide.plan.has(Crop));
}

#[test]
fn the_picture_fits_whole_by_width_when_tall_and_capped_when_tiny() {
    let k = K::default();
    let canvas = p(360.0, 726.0).plan.canvas;
    let o = FitOptions { win_w: 360.0, capture_scale: 3.0, app_unit: 1.125 };
    let land = fit_image(canvas, (2688.0, 1216.0), &o, &k);
    assert_eq!(land.x.round(), 29.0);
    assert_eq!((2688.0 * land.s).round(), 302.0);
    let tall = fit_image(canvas, (1216.0, 12000.0), &o, &k);
    assert_eq!(tall.mode, FitMode::Width);
    assert_eq!(tall.y.round(), canvas.y + 12.0);
    let tiny = fit_image(canvas, (120.0, 60.0), &o, &k);
    assert_eq!(tiny.mode, FitMode::Capped);
    assert!((tiny.s * 3.0 * 1.125 - 4.0).abs() < 1e-6);
    assert!(tiny.nearest);
}

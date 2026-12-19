//! The mock-up's 19 boundary tests (`plan.test.mjs`), one u either side of
//! each threshold, plus the ones the port adds.

use super::*;
use crate::view::{FitMode, FitOptions, fit_image};
use Item::*;

fn p(w: f32, h: f32) -> Plan {
    plan(w, h, false, &K::default())
}

fn typing(w: f32, h: f32) -> Plan {
    plan(w, h, true, &K::default())
}

fn ids(plan: &Plan) -> Vec<Item> {
    plan.inline().collect()
}

#[test]
fn rails_and_bars_meet_at_w_over_h_1() {
    assert_eq!(p(400.0, 401.0).mode, Mode::Bars);
    assert_eq!(p(400.0, 400.0).mode, Mode::Rails);
    assert_eq!(p(401.0, 400.0).mode, Mode::Rails);
}

#[test]
fn options_row_gives_way_to_style_at_h_564_7() {
    assert_eq!(p(360.0, 565.0).rows, Some(Rows::Full));
    assert_eq!(p(360.0, 564.0).rows, Some(Rows::Two));
    assert!(p(360.0, 564.0).has(Style));
    assert!(!p(360.0, 565.0).has(Style));
}

#[test]
fn two_bars_give_way_to_one_at_h_382_4() {
    assert_eq!(p(360.0, 383.0).rows, Some(Rows::Two));
    assert_eq!(p(360.0, 382.0).rows, Some(Rows::One));
}

#[test]
fn top_bar_space_yields_at_w_388() {
    assert_eq!(p(388.0, 726.0).sep, 8.0);
    assert_eq!(p(387.0, 726.0).sep, 0.0);
    assert!(p(387.0, 726.0).more.is_empty());
}

#[test]
fn top_bar_output_leaves_at_w_356() {
    assert!(p(356.0, 726.0).more.is_empty());
    assert_eq!(p(356.0, 726.0).sep, 0.0);
    assert_eq!(p(355.0, 726.0).more, [Copy, Share]);
    assert!(p(355.0, 726.0).has(More));
}

#[test]
fn top_bar_crop_leaves_second() {
    let k = K::default();
    assert_eq!(pack_top(288.0, &k).more, [Copy, Share]);
    assert_eq!(pack_top(287.0, &k).more, [Crop, Copy, Share]);
}

#[test]
fn inline_swatches_in_bars_from_w_500() {
    assert_eq!(p(500.0, 726.0).options, Options::Full);
    assert_eq!(p(499.0, 726.0).options, Options::Short);
}

#[test]
fn inline_swatches_in_rails_from_h_500() {
    assert_eq!(p(1400.0, 500.0).options, Options::Full);
    assert_eq!(p(1400.0, 499.0).options, Options::Short);
}

#[test]
fn typing_keeps_the_top_bar_from_h_382_4() {
    assert!(typing(360.0, 383.0).keep_top);
    assert!(!typing(360.0, 382.0).keep_top);
}

#[test]
fn rails_copy_and_share_leave_at_a_third_of_w() {
    assert!(p(848.0, 290.0).has(Copy));
    assert!(!p(847.0, 290.0).has(Copy));
    assert_eq!(p(847.0, 290.0).more, [Copy, Share]);
}

#[test]
fn rails_options_collapse_to_style_second() {
    assert_eq!(p(706.0, 290.0).options, Options::Short);
    assert_eq!(p(705.0, 290.0).options, Options::Popover);
    assert!(p(705.0, 290.0).has(Style));
    assert!(p(705.0, 290.0).has(Crop));
}

#[test]
fn rails_crop_leaves_third_then_tools_one_at_a_time() {
    assert!(p(524.0, 290.0).has(Crop));
    assert!(!p(523.0, 290.0).has(Crop));
    assert_eq!(p(523.0, 290.0).more[0], Crop);
    let tight = p(400.0, 290.0);
    assert_eq!(tight.more_tools, [Marker, Redact, Box]);
    assert!(tight.has(Pen));
}

#[test]
fn typing_rails_drop_the_action_rail_when_the_share_is_short() {
    let d = typing(796.0, 92.0);
    assert!(!d.keep_actions);
    assert_eq!(d.canvas.w.round(), 584.0);
    let d2 = typing(796.0, 134.0);
    assert_eq!(d2.group(GroupId::Text).unwrap().cols, 2);
    assert_eq!(d2.canvas.w.round(), 680.0);
    assert!(typing(1280.0, 771.0).keep_actions);
}

#[test]
fn groups_never_split_and_pen_never_leaves() {
    let mut w = 160.0;
    while w <= 1600.0 {
        let mut h = 90.0;
        while h <= 1000.0 {
            for editing in [false, true] {
                let plan = plan(w, h, editing, &K::default());
                let a = ids(&plan);
                assert_eq!(a.contains(&Undo), a.contains(&Redo), "undo/redo split at {w}x{h}");
                assert_eq!(a.contains(&Copy), a.contains(&Share), "copy/share split at {w}x{h}");
                assert_eq!(plan.more.contains(&Copy), plan.more.contains(&Share), "more split at {w}x{h}");
                if !editing && plan.rows != Some(Rows::One) {
                    assert!(a.contains(&Pen), "pen left at {w}x{h}");
                }
                if !editing {
                    for id in [Close, Done, Undo] {
                        assert!(a.contains(&id), "{id:?} missing at {w}x{h}");
                    }
                }
            }
            h += 11.0;
        }
        w += 7.0;
    }
}

#[test]
fn rails_over_the_share_fall_back_to_one_bar() {
    let plan = p(267.0, 104.0);
    assert_eq!(plan.rows, Some(Rows::One));
    assert!(plan.fallback);
    let items: Vec<Placed> = plan.groups.iter().flat_map(|g| g.items.iter().copied()).collect();
    for a in &items {
        for b in &items {
            if a != b {
                assert!(
                    a.rect.right() <= b.rect.x + 0.01 || b.rect.right() <= a.rect.x + 0.01,
                    "{:?} overlaps {:?}",
                    a.item,
                    b.item
                );
            }
        }
    }
    let next = p(268.0, 290.0);
    assert!(next.mode == Mode::Rails || next.rows == Some(Rows::One));
}

#[test]
fn space_yields_before_controls_in_bars() {
    let plan = p(360.0, 726.0);
    assert_eq!(plan.sep, 0.0);
    assert!(plan.more.is_empty());
}

#[test]
fn one_bar_sends_style_then_the_tool_button_to_more() {
    assert_eq!(p(320.0, 356.0).more, [Style, Crop, Copy, Share]);
    assert_eq!(p(307.0, 356.0).more, [Tools, Style, Crop, Copy, Share]);
    let h = p(267.0, 356.0);
    assert_eq!(h.more, [Tools, Style, Crop, Copy, Share]);
    assert_eq!(ids(&h), [Close, Undo, Redo, More, Done]);
}

#[test]
fn ladder_rows_keep_their_canvas_sizes() {
    let rows: [(&str, f32, f32, bool, f32, f32, Mode); 11] = [
        // The options row is a bar (8 u more than the mock-up's), and a
        // rail whose tools carry names is 6 u wider a column.
        ("A", 360.0, 726.0, false, 348.0, 534.0, Mode::Bars),
        ("B", 796.0, 290.0, false, 544.0, 290.0, Mode::Rails),
        ("C", 360.0, 476.0, true, 348.0, 346.0, Mode::Bars),
        ("C2", 360.0, 430.0, true, 348.0, 300.0, Mode::Bars),
        ("E", 1280.0, 771.0, false, 1082.0, 771.0, Mode::Rails),
        ("E2", 889.0, 622.0, false, 691.0, 622.0, Mode::Rails),
        ("F", 640.0, 771.0, false, 628.0, 579.0, Mode::Bars),
        ("G", 320.0, 771.0, false, 308.0, 579.0, Mode::Bars),
        ("G2", 640.0, 385.0, false, 442.0, 385.0, Mode::Rails),
        ("H", 267.0, 356.0, false, 255.0, 288.0, Mode::Bars),
        ("I", 1067.0, 231.0, false, 719.0, 231.0, Mode::Rails),
    ];
    for (name, w, h, editing, cw, ch, mode) in rows {
        let plan = plan(w, h, editing, &K::default());
        assert_eq!(plan.mode, mode, "{name}");
        assert_eq!(plan.canvas.w.round(), cw, "{name} canvas w");
        assert_eq!(plan.canvas.h.round(), ch, "{name} canvas h");
    }
    assert_eq!(p(796.0, 290.0).more, [Copy, Share]);
    assert_eq!(p(320.0, 771.0).more, [Copy, Share]);
    assert_eq!(p(640.0, 771.0).options, Options::Full);
}

#[test]
fn fit_whole_width_for_tall_capped_for_tiny_and_the_edge_guard() {
    let canvas = p(360.0, 726.0).canvas;
    let o = FitOptions { win_w: 360.0, capture_scale: 3.0, app_unit: 1.125 };
    let k = K::default();
    let land = fit_image(canvas, (2688.0, 1216.0), &o, &k);
    assert_eq!(land.x.round(), 29.0);
    assert_eq!((2688.0 * land.s).round(), 302.0);
    let tall = fit_image(canvas, (1216.0, 12000.0), &o, &k);
    assert_eq!(tall.mode, FitMode::Width);
    assert_eq!(tall.y.round(), canvas.y + 12.0);
    let tiny = fit_image(canvas, (120.0, 60.0), &o, &k);
    assert_eq!(tiny.mode, FitMode::Capped);
    assert!((tiny.s * 3.0 * 1.125 - 4.0).abs() < 1e-5);
    assert!(tiny.nearest);
}

// ---- added by the port ----------------------------------------------------

#[test]
fn every_capability_stays_one_tap_away() {
    let mut w = 160.0;
    while w <= 1600.0 {
        let mut h = 90.0;
        while h <= 1000.0 {
            let plan = p(w, h);
            let a = ids(&plan);
            for item in [Crop, Copy, Share] {
                assert!(a.contains(&item) || plan.more.contains(&item), "{item:?} lost at {w}x{h}");
            }
            for tool in TOOLS {
                let reachable = a.contains(&tool)
                    || plan.more_tools.contains(&tool)
                    || a.contains(&Tool)
                    || plan.more.contains(&Tools);
                assert!(reachable, "{tool:?} lost at {w}x{h}");
            }
            let options = plan.options != Options::Popover || a.contains(&Style) || plan.more.contains(&Style);
            assert!(options, "options lost at {w}x{h}");
            if plan.has(More) {
                assert!(!plan.more.is_empty(), "an empty More at {w}x{h}");
            }
            h += 13.0;
        }
        w += 9.0;
    }
}

#[test]
fn chrome_stays_inside_the_container() {
    for (w, h) in [(360.0, 726.0), (796.0, 290.0), (1280.0, 771.0), (267.0, 356.0), (1067.0, 231.0)] {
        let plan = p(w, h);
        for group in &plan.groups {
            assert!(group.rect.x >= 0.0 && group.rect.right() <= w + 0.01, "{w}x{h} {:?}", group.id);
            assert!(group.rect.y >= 0.0 && group.rect.bottom() <= h + 0.01, "{w}x{h} {:?}", group.id);
        }
        assert!(plan.share() <= 0.34 + 1e-3, "share {w}x{h}");
    }
}

#[test]
fn ladder_a_matches_the_approved_screen() {
    let a = p(360.0, 726.0);
    let top: Vec<Item> = a.group(GroupId::Top).unwrap().items.iter().map(|p| p.item).collect();
    assert_eq!(top, [Close, Crop, Undo, Redo, Copy, Share, Done]);
    assert_eq!(a.options, Options::Short);
    assert_eq!(a.tool_rows, 1);
    let b = p(796.0, 290.0);
    let tools: Vec<Item> = b.group(GroupId::Tools).unwrap().items.iter().map(|p| p.item).collect();
    assert_eq!(tools, [Pen, Marker, Arrow, Box, Text, Redact, Crop]);
    assert_eq!(b.group(GroupId::Tools).unwrap().cols, 2);
    // Done sits at the action rail's bottom.
    let done = b.rect_of(Done).unwrap();
    assert_eq!(done.bottom(), 290.0 - 6.0 - 4.0);
}

// ---- names under the tools, and the faces of the controls --------------------

fn with(labels: Labels) -> K {
    K { labels, ..K::default() }
}

fn tool_cells(plan: &Plan) -> Vec<Rect> {
    plan.group(GroupId::Tools).unwrap().items.iter().filter(|p| p.item.is_tool() || p.item == Crop).map(|p| p.rect).collect()
}

#[test]
fn names_show_in_a_bar_while_each_keeps_its_inset_from_w_344() {
    let k = K::default();
    assert!(p(344.0, 726.0).labels);
    assert!(!p(343.0, 726.0).labels);
    for w in [344.0, 360.0, 640.0] {
        for cell in tool_cells(&p(w, 726.0)) {
            assert!(k.pill(cell).w >= k.label_w + 2.0 * k.label_inset, "a name too close to its pill's edge at {w}");
        }
    }
    // The six tools stay on the bar without their names: nothing left.
    let narrow = p(320.0, 771.0);
    assert!(!narrow.labels && narrow.more_tools.is_empty());
    assert_eq!(tool_cells(&narrow).len(), 6);
}

#[test]
fn names_show_in_a_rail_where_the_wider_cells_fit_the_share() {
    let k = K::default();
    // Copy and Share are in More either side: the names cost no control.
    assert!(p(742.0, 290.0).labels);
    assert!(!p(741.0, 290.0).labels);
    assert_eq!(p(742.0, 290.0).more, p(741.0, 290.0).more);
    assert_eq!(p(742.0, 290.0).options, p(741.0, 290.0).options);
    for (w, h) in [(796.0, 290.0), (1280.0, 771.0), (889.0, 622.0), (640.0, 385.0), (1067.0, 231.0)] {
        let plan = p(w, h);
        assert!(plan.labels, "{w}x{h}");
        assert!(plan.share() <= k.share + 1e-3, "{w}x{h}");
        for cell in tool_cells(&plan) {
            assert!(k.pill(cell).w >= k.label_w + 2.0 * k.label_inset, "{w}x{h}");
        }
    }
}

#[test]
fn a_name_never_costs_a_control_its_place() {
    let (fit, never) = (K::default(), with(Labels::Never));
    let mut w = 160.0;
    while w <= 1600.0 {
        let mut h = 90.0;
        while h <= 1000.0 {
            let (a, b) = (plan(w, h, false, &fit), plan(w, h, false, &never));
            assert_eq!(ids(&a), ids(&b), "inline at {w}x{h}");
            assert_eq!((&a.more, &a.more_tools, a.options), (&b.more, &b.more_tools, b.options), "overflow at {w}x{h}");
            assert!(!b.labels);
            if a.mode == Mode::Rails && a.labels {
                assert!(a.share() <= fit.share + 1e-3, "share at {w}x{h}");
            }
            h += 13.0;
        }
        w += 9.0;
    }
}

#[test]
fn the_other_candidates_are_one_constant_away() {
    assert_eq!(LABELS, Labels::Fit);
    let (always, never) = (with(Labels::Always), with(Labels::Never));
    // Always: names in the quarter column too, and on rail cells made for
    // them from the start.
    assert!(plan(320.0, 771.0, false, &always).labels);
    assert!(plan(741.0, 290.0, false, &always).labels);
    // Never: buttons, and the rails as wide as before the names fitted.
    let desk = plan(1280.0, 771.0, false, &never);
    assert!(!desk.labels && !plan(360.0, 726.0, false, &never).labels);
    assert_eq!(desk.group(GroupId::Tools).unwrap().rect.w, 56.0);
    assert_eq!(desk.canvas.w, 1088.0);
}

#[test]
fn faces_keep_the_gutter_from_their_group_and_twice_the_inset_apart() {
    let k = K::default();
    assert_eq!(k.face_inset(), 2.0);
    for (w, h) in [(360.0, 726.0), (320.0, 771.0), (796.0, 290.0), (1280.0, 771.0), (1067.0, 231.0)] {
        let plan = p(w, h);
        let group = plan.group(GroupId::Tools).unwrap();
        let pills: Vec<Rect> = group.items.iter().map(|placed| k.pill(placed.rect)).collect();
        for pill in &pills {
            assert!(pill.x - group.rect.x >= k.gut - 0.01 && group.rect.right() - pill.right() >= k.gut - 0.01, "sides at {w}x{h}");
            assert!(pill.y - group.rect.y >= k.gut - 0.01 && group.rect.bottom() - pill.bottom() >= k.gut - 0.01, "ends at {w}x{h}");
            assert_eq!(pill.h, k.btn - 2.0 * k.face_inset());
        }
        for a in &pills {
            for b in &pills {
                let apart_x = (b.x - a.right()).max(a.x - b.right());
                let apart_y = (b.y - a.bottom()).max(a.y - b.bottom());
                assert!(a == b || apart_x.max(apart_y) >= 2.0 * k.face_inset() - 0.01, "pills touch at {w}x{h}");
            }
        }
    }
}

#[test]
fn the_options_row_is_a_bar_and_a_second_tool_row_sits_under_the_first() {
    let k = K::default();
    let a = p(360.0, 726.0);
    let (options, tools) = (a.group(GroupId::Options).unwrap(), a.group(GroupId::Tools).unwrap());
    assert_eq!(options.rect.h, k.bar);
    assert_eq!(tools.rect.y - options.rect.bottom(), k.gut);
    // 300 u wide and tall: the six tools take two rows of three.
    let two = p(300.0, 900.0);
    assert_eq!(two.tool_rows, 2);
    let group = two.group(GroupId::Tools).unwrap();
    assert_eq!(group.rect.h, k.bar + k.btn);
    let last = group.items.last().unwrap().rect;
    assert_eq!(group.rect.bottom() - last.bottom(), k.pad());
}

#[test]
fn a_wide_option_holds_its_name_in_a_row_and_not_in_a_rail() {
    let k = K::default();
    let row = k.pill(Rect::new(0.0, 0.0, 64.0, k.btn));
    let rail = k.pill(Rect::new(0.0, 0.0, k.btn, k.btn));
    assert!(k.label_fits(row.w, k.opt_label_w));
    assert!(!k.label_fits(rail.w, k.opt_label_w));
}

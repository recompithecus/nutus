//! The Theme page with more themes than fit: what is built, and where the
//! keyboard and the scroll are as the list and the look change.

use std::time::{Duration, Instant};

use denial_look::Look;
use gpui::{Bounds, Pixels, TestAppContext, TestBackgroundExecutorExt, point, size};
use serde_json::json;

use super::*;
use crate::settings::page_tests::{Page, page, theme};
use crate::settings::test_window;

/// The page with forty themes, `t10` to `t49`, under Denial's own.
fn forty(cx: &mut TestAppContext) -> Page {
    let ids: Vec<String> = (10..50).map(|ix| format!("t{ix}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    page(&ids, json!({}), cx)
}

fn drawn(page: &mut Page, id: &str) -> Option<Bounds<Pixels>> {
    page.view.update(&mut page.cx, |_, cx| cx.notify());
    test_window::frame(&page.cx);
    page.cx.debug_bounds(format!("theme-{id}").leak())
}

/// Turns the wheel over the page, a notch at a time.
fn wheel(page: &mut Page, by: f32) {
    let notch = 100_f32.copysign(by);
    for _ in 0..(by / notch) as usize {
        page.cx.simulate_event(gpui::ScrollWheelEvent {
            position: point(px(700.), px(400.)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(notch))),
            ..Default::default()
        });
        test_window::frame(&page.cx);
    }
}

#[gpui::test]
fn only_the_rows_near_the_screen_are_built(cx: &mut TestAppContext) {
    let mut page = forty(cx);
    assert!(drawn(&mut page, "denial").is_some());
    assert!(drawn(&mut page, "t49").is_none(), "far below, and built");
    wheel(&mut page, -4000.);
    assert!(drawn(&mut page, "t49").is_some());
    assert!(drawn(&mut page, "t10").is_none(), "far above, and built");
}

#[gpui::test]
fn the_stops_change_with_the_list_and_not_in_a_draw(cx: &mut TestAppContext) {
    let page = page(&["ash", "ink"], json!({}), cx);
    let mut cx = page.cx.clone();
    page.view.update(&mut cx, |this, cx| {
        let ink = this.themes.list.stops["ink"].clone();
        let rows = this.themes.rows.iter().filter(|row| row.id != "ash");
        this.take_themes(rows.cloned().collect(), cx);
        let mut stops: Vec<_> = this.themes.list.stops.keys().cloned().collect();
        stops.sort();
        assert_eq!(stops, ["denial", "ink"]);
        assert!(
            this.themes.list.stops["ink"] == ink,
            "one that stays keeps its own"
        );
    });
}

#[gpui::test]
fn the_keyboard_brings_its_row_into_view(cx: &mut TestAppContext) {
    let mut page = forty(cx);
    for width in [1000., 420.] {
        page.cx.simulate_resize(size(px(width), px(720.)));
        test_window::frame(&page.cx);
        let clear = page.view.read_with(&page.cx, |this, _| {
            let bar = this.m(this.theme().sizes.bar);
            px(if this.wide { 0.0 } else { bar })
        });
        page.view
            .update(&mut page.cx, |this, _| this.themes.list.to_top());
        drawn(&mut page, "denial");
        page.click("theme-denial");
        for (key, id) in [
            ("shift-tab", "t49"),
            ("up", "t48"),
            ("tab", "t49"),
            ("tab", "denial"),
            ("down", "t10"),
        ] {
            page.keys(key);
            assert_eq!(page.on().as_deref(), Some(id), "{key} at {width}");
            let row = drawn(&mut page, id).expect("it is drawn");
            let whole = row.top() >= clear && row.bottom() <= px(720.);
            assert!(whole, "{id} at {row:?}, {width} wide");
        }
        page.keys(&["down"; 20].join(" "));
        assert_eq!(page.on().as_deref(), Some("t30"));
        let row = drawn(&mut page, "t30").expect("it is drawn");
        assert!(row.top() >= clear && row.bottom() <= px(720.), "{row:?}");
    }
}

#[gpui::test]
fn the_keyboard_stays_on_a_row_scrolled_away(cx: &mut TestAppContext) {
    let mut page = forty(cx);
    page.keys("tab down down");
    assert_eq!(page.on().as_deref(), Some("t11"));
    wheel(&mut page, -4000.);
    assert!(drawn(&mut page, "t49").is_some_and(|row| row.top() < px(720.)));
    page.press("enter");
    page.until_applied(1);
    assert_eq!(page.in_use(), "t11");
    // And goes on from there, not from what is on the screen.
    page.keys("down");
    assert_eq!(page.on().as_deref(), Some("t12"));
    let row = drawn(&mut page, "t12").expect("back in view");
    assert!(row.top() >= px(0.) && row.bottom() <= px(720.));
}

#[gpui::test]
fn a_theme_that_comes_or_goes_above_moves_no_row_on_screen(cx: &mut TestAppContext) {
    let mut page = forty(cx);
    page.keys("tab down");
    wheel(&mut page, -1000.);
    let before = drawn(&mut page, "t30").expect("on the screen");
    page.put("aaa", &theme("aaa"));
    page.read_again();
    assert_eq!(page.rows().len(), 42);
    assert_eq!(drawn(&mut page, "t30"), Some(before));
    // The one with the keyboard on it goes, and another below the screen.
    for id in ["t10", "t49"] {
        std::fs::remove_file(page.file(id)).unwrap();
    }
    page.read_again();
    assert_eq!(page.rows().len(), 40);
    assert_eq!(drawn(&mut page, "t30"), Some(before));
    assert_eq!(page.on(), None);
    page.keys("tab");
    assert_eq!(page.on().as_deref(), Some("denial"));
}

#[gpui::test]
fn the_page_and_its_place_stay_as_the_theme_changes(cx: &mut TestAppContext) {
    let mut page = forty(cx);
    wheel(&mut page, -600.);
    let top = |page: &Page| {
        page.view.read_with(&page.cx, |this, _| {
            this.themes.list.state.logical_scroll_top()
        })
    };
    let before = top(&page);
    assert!(before.item_ix > 5);
    // Larger text, so every row is of another height.
    let large = json!({"format": 1, "id": "t20", "name": "T20",
        "apps": {"typeScale": {"title": 24, "body": 21}}});
    page.put("t20", &large.to_string());
    let look = Look::from_settings(&json!({"appearance": {"theme": "t20"}}));
    assert_eq!(look.theme.id, "t20");
    page.view
        .update(&mut page.cx, |this, cx| this.receive_look(look, cx));
    page.view.read_with(&page.cx, |this, _| {
        assert_eq!(this.look.theme.id, "denial", "the old look leaves first");
        assert!(this.theme_fade(Instant::now()).is_some());
    });
    let row = drawn(&mut page, "t25").expect("on the screen").size.height;
    page.cx.executor().advance_clock(Duration::from_millis(400));
    page.settle();
    page.view.read_with(&page.cx, |this, _| {
        assert_eq!(this.look.theme.id, "t20");
        assert!(this.theme_fade(Instant::now()).is_none());
        assert!(this.screen == Screen::Themes);
    });
    assert_eq!(top(&page).item_ix, before.item_ix);
    let taller = drawn(&mut page, "t25").expect("on the screen").size.height;
    assert!(taller > row, "measured again: {taller:?} after {row:?}");
}

#[gpui::test]
fn the_page_opens_at_its_top(cx: &mut TestAppContext) {
    let mut page = forty(cx);
    wheel(&mut page, -2000.);
    page.view.update_in(&mut page.cx, |this, window, cx| {
        this.open(Screen::named("style").unwrap(), window, cx);
        this.open(Screen::Themes, window, cx);
    });
    page.settle();
    assert!(drawn(&mut page, "denial").is_some_and(|row| row.top() > px(0.)));
}

#[test]
fn the_ends_that_stay_are_told_from_the_middle() {
    let rows = |ids: &str| -> Vec<ThemeRow> {
        let row = |id: char| ThemeRow {
            id: id.to_lowercase().to_string(),
            name: Default::default(),
            detail: Default::default(),
            swatches: None,
            usable: id.is_lowercase(),
        };
        ids.chars().map(row).collect()
    };
    let ends = |old: &str, new: &str| same_ends(&rows(old), &rows(new));
    assert_eq!(ends("", "abc"), (0, 0));
    assert_eq!(ends("abc", "abxc"), (2, 1));
    assert_eq!(ends("abc", "ac"), (1, 1));
    assert_eq!(ends("aaa", "aa"), (2, 0));
    // One that can no longer be picked loses its stop.
    assert_eq!(ends("abc", "aBc"), (1, 1));
    let next = |ids: &str, at, back| ThemeList::next(&rows(ids), at, back);
    assert_eq!(next("aBc", Some(0), false), Some(2));
    assert_eq!(next("aBc", Some(0), true), Some(2));
    assert_eq!(next("aBc", None, false), Some(0));
    assert_eq!(next("aBC", None, true), Some(0));
    assert_eq!(next("AB", None, false), None);
}

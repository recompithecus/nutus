//! What a theme that sets `surfaces` takes over, on real theme files.

use gpui::TestAppContext;
use serde_json::{Value, json};

use super::*;
use crate::catalog;
use crate::settings::page_tests::{Page, page};
use crate::settings::test_window;
use denial_look::Look;

/// Every setting there is that goes with a material.
fn rows() -> Vec<&'static Item> {
    catalog::items()
        .map(|(_, _, item)| item)
        .filter(|item| item.only.is_some_and(|(key, _)| key == MATERIAL))
        .collect()
}

fn surfaces() -> &'static Item {
    catalog::find(MATERIAL).unwrap()
}

/// The page with a theme file for each way to set `surfaces`, the user's
/// own Surfaces `kept`, on `style` with every card open.
fn shown(kept: &str, cx: &mut TestAppContext) -> Page {
    let mut page = page(&["ink"], json!({"transparencyMode": kept}), cx);
    for (id, name, surfaces) in [("solid", "Slate", "opaque"), ("clear", "Haze", "glass")] {
        let file = json!({"format": 1, "id": id, "name": name, "surfaces": surfaces, "apps": {}});
        page.put(id, &file.to_string());
    }
    page.read_again();
    page.view.update_in(&mut page.cx, |this, window, cx| {
        this.expanded_sections.insert("Material effects");
        this.open(super::super::Screen::named("style").unwrap(), window, cx);
    });
    page.settle();
    page
}

/// Has the page's look follow the theme `id`, at once.
fn wear(page: &mut Page, id: &str) {
    let settings = json!({"appearance": {"theme": id}, "animations": {"durationScale": 0}});
    let look = Look::from_settings(&settings);
    assert_eq!(look.theme.id, id);
    page.view
        .update(&mut page.cx, |this, cx| this.receive_look(look, cx));
    test_window::frame(&page.cx);
}

/// The keys of the rows that show, and of those the ones that can change.
fn split(page: &Page) -> (Vec<&'static str>, Vec<&'static str>) {
    page.view.read_with(&page.cx, |this, _| {
        let showing: Vec<_> = rows()
            .into_iter()
            .filter(|item| this.applies(item))
            .collect();
        let free = showing
            .iter()
            .filter(|item| this.taken_over(item).is_none());
        let free = free.map(|item| item.key).collect();
        (showing.iter().map(|item| item.key).collect(), free)
    })
}

#[test]
fn every_glass_and_blur_setting_goes_with_a_material() {
    for (page, section, item) in catalog::items().filter(|(page, ..)| page.id == "style") {
        let marked = item.only.is_some_and(|(key, _)| key == MATERIAL);
        let path = match item.source {
            catalog::Source::Range(path, ..)
            | catalog::Source::Denial(path)
            | catalog::Source::Words(path, _) => path,
            _ => "",
        };
        let glass = path.starts_with("appearance.glass.")
            || path.starts_with("appearance.backdropBlur")
            || matches!(
                path,
                "appearance.panelOpacity" | "appearance.cardOpacity" | "appearance.appsRealGlass"
            )
            || section.disclosure == Some("Material effects");
        assert_eq!(glass, marked, "{} › {}", page.id, item.key);
    }
    assert!(rows().len() > 20);
}

#[gpui::test]
fn a_solid_theme_takes_over_surfaces_and_every_row_under_it(cx: &mut TestAppContext) {
    let mut page = shown("glass", cx);
    let (before, free) = split(&page);
    assert_eq!(
        before, free,
        "Denial's own look leaves them all to the user"
    );
    wear(&mut page, "solid");
    let (after, free) = split(&page);
    assert_eq!(after, before, "none is hidden");
    assert!(free.is_empty(), "still free: {free:?}");
    page.view.read_with(&page.cx, |this, _| {
        assert_eq!(this.picked_now(surfaces()), Some(SOLID));
        assert_eq!(this.taken_over(surfaces()).unwrap(), "Slate sets this");
        let frost = catalog::find("style.frost").unwrap();
        assert_eq!(this.taken_over(frost).unwrap(), "Not used with Slate");
        assert_eq!(this.detail(frost).unwrap(), "How much glass blurs");
        let roundness = catalog::find("style.corners").unwrap();
        assert_eq!(this.taken_over(roundness), None);
    });
    // Back under a theme that says nothing, all is the user's again.
    wear(&mut page, "ink");
    assert_eq!(split(&page), (before.clone(), before));
    page.view.read_with(&page.cx, |this, _| {
        assert_eq!(this.picked_now(surfaces()), Some(GLASS));
        assert_eq!(
            this.kept("appearance.transparencyMode"),
            Some(&json!("glass"))
        );
    });
    assert!(page.applied().is_empty(), "nothing was written");
}

#[gpui::test]
fn a_glass_theme_leaves_the_glass_to_the_user(cx: &mut TestAppContext) {
    for (kept, still) in [("off", false), ("blur", true)] {
        let mut page = shown(kept, cx);
        wear(&mut page, "clear");
        let (showing, free) = split(&page);
        assert!(free.contains(&"style.glassThickness"), "with {kept}");
        assert_eq!(showing.contains(&"style.quality"), still, "with {kept}");
        assert!(!free.contains(&"style.quality"), "with {kept}");
        page.view.read_with(&page.cx, |this, _| {
            assert_eq!(this.picked_now(surfaces()), Some(GLASS));
            assert_eq!(this.taken_over(surfaces()).unwrap(), "Haze sets this");
        });
    }
}

#[gpui::test]
fn a_tap_on_a_row_the_theme_took_over_does_nothing(cx: &mut TestAppContext) {
    let mut page = shown("glass", cx);
    // The page as tall as it is, so every row is there to tap.
    page.cx
        .simulate_resize(gpui::size(gpui::px(1000.), gpui::px(6000.)));
    wear(&mut page, "solid");
    page.settle();
    for key in rows().iter().map(|item| item.key).chain([MATERIAL]) {
        let shows = page.view.read_with(&page.cx, |this, _| {
            this.applies(catalog::find(key).unwrap())
        });
        if !shows {
            continue;
        }
        let row = page
            .cx
            .debug_bounds(format!("row-{key}").leak())
            .unwrap_or_else(|| panic!("{key} is drawn"));
        for across in [0.1, 0.5, 0.9] {
            let at = gpui::point(
                row.left() + row.size.width * across,
                row.bottom() - row.size.height * 0.3,
            );
            page.cx.simulate_click(at, gpui::Modifiers::none());
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(150));
    test_window::frame(&page.cx);
    assert!(page.applied().is_empty());
    page.view.read_with(&page.cx, |this, _| {
        assert_eq!(
            this.kept("appearance"),
            Some(&json!({"transparencyMode": "glass"}))
        );
    });
}

/// The nodes a screen reader is given, each as its JSON.
fn read_aloud(page: &mut Page) -> Vec<Value> {
    page.cx.simulate_accessibility_activation();
    page.view.update(&mut page.cx, |_, cx| cx.notify());
    test_window::frame(&page.cx);
    let tree = page.cx.update(|window, _| window.debug_a11y_tree_json());
    let mut nodes = Vec::new();
    let mut left = vec![serde_json::from_str::<Value>(&tree.expect("a tree")).unwrap()];
    while let Some(value) = left.pop() {
        match value {
            Value::Object(object) => {
                left.extend(object.values().cloned());
                nodes.push(Value::Object(object));
            }
            Value::Array(all) => left.extend(all),
            _ => {}
        }
    }
    nodes
}

#[gpui::test]
fn a_screen_reader_is_told_why(cx: &mut TestAppContext) {
    let mut page = shown("glass", cx);
    let told = |nodes: &[Value], what: &str| {
        let text: Vec<String> = nodes.iter().map(Value::to_string).collect();
        text.iter().any(|node| node.contains(what))
    };
    let free = read_aloud(&mut page);
    assert!(!told(&free, "sets this"));
    wear(&mut page, "solid");
    let nodes = read_aloud(&mut page);
    let row = nodes
        .iter()
        .filter(|node| node.to_string().contains("Slate sets this"))
        .min_by_key(|node| node.to_string().len())
        .expect("the Surfaces row is read out");
    let row = row.to_string();
    for part in ["Surfaces", "Solid"] {
        assert!(row.contains(part), "{part} in {row}");
    }
    assert!(told(&nodes, "Not used with Slate"));
}

/// The sections of the Material effects card.
fn card() -> &'static [Section] {
    let Some(catalog::Content::Settings(sections)) =
        catalog::page("style").map(|page| &page.content)
    else {
        panic!("the style page");
    };
    sections
        .chunk_by(|a, b| a.disclosure == b.disclosure)
        .find(|group| group[0].disclosure == Some("Material effects"))
        .unwrap()
}

#[gpui::test]
fn the_card_says_it_once_and_a_mixed_one_leaves_it_to_its_rows(cx: &mut TestAppContext) {
    let mut page = shown("blur", cx);
    let said = |page: &Page| {
        page.view.read_with(&page.cx, |this, _| {
            let by_rows = rows().into_iter().filter(|item| {
                this.applies(item) && this.taken_over(item).is_some() && !this.said_by_card(item)
            });
            let by_rows: Vec<_> = by_rows.map(|item| item.key).collect();
            (this.unused_card(card()), by_rows)
        })
    };
    assert_eq!(said(&page), (None, vec![]));
    assert!(page.cx.debug_bounds("card-note").is_none());
    wear(&mut page, "solid");
    assert_eq!(said(&page), (Some("Not used with Slate".into()), vec![]));
    assert!(page.cx.debug_bounds("card-note").is_some());
    wear(&mut page, "clear");
    let rows = vec!["style.quality", "style.panels", "style.cards"];
    assert_eq!(said(&page), (None, rows));
}

#[gpui::test]
fn welcome_leaves_the_surfaces_to_a_theme_that_sets_them(cx: &mut TestAppContext) {
    let mut page = shown("glass", cx);
    page.view.update(&mut page.cx, |this, cx| {
        let mut welcome = super::super::welcome::Welcome::new(&this.look);
        welcome.step = 3;
        this.welcome = Some(welcome);
        cx.notify();
    });
    wear(&mut page, "solid");
    page.settle();
    let tap_blur = |page: &mut Page| {
        let row = page.cx.debug_bounds("row-blur").expect("Blur is drawn");
        page.cx
            .simulate_click(row.center(), gpui::Modifiers::none());
    };
    tap_blur(&mut page);
    let said = read_aloud(&mut page);
    let rows = said
        .iter()
        .filter(|node| node["description"] == "Slate sets this");
    assert_eq!(rows.count(), 3, "each of the three choices says why");
    assert!(page.applied().is_empty());
    wear(&mut page, "ink");
    tap_blur(&mut page);
    page.until_applied(1);
    assert_eq!(
        page.applied()[0].1["appearance"],
        json!({"transparencyMode": "blur"})
    );
}

#[gpui::test]
fn a_theme_for_the_shell_only_takes_them_over_by_its_own_name(cx: &mut TestAppContext) {
    let mut page = shown("glass", cx);
    let file = json!({"format": 1, "id": "tin", "name": "Tin", "surfaces": "opaque", "shell": {}});
    page.put("tin", &file.to_string());
    page.read_again();
    let look = Look::from_settings(&json!({"appearance": {"theme": "tin"}}));
    page.view.update(&mut page.cx, |this, cx| {
        this.change(
            "Theme",
            |document| crate::denial::put(document, "appearance.theme", json!("tin")),
            cx,
        );
        this.list_themes(cx);
        this.receive_look(look, cx);
    });
    test_window::frame(&page.cx);
    page.view.read_with(&page.cx, |this, _| {
        assert_eq!(this.look.theme.id, "denial");
        assert_eq!(this.picked_now(surfaces()), Some(SOLID));
        assert_eq!(this.taken_over(surfaces()).unwrap(), "Tin sets this");
    });
}

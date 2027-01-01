//! The rows a plugin's page shows and acts with, off the wire. The pages in
//! `fixtures` are a quota plugin's, as the shell sends them.

use serde_json::{Value, json};

use super::super::plugin_meters::Tone;
use super::super::plugin_options::pages;
use super::*;

fn page(rows: Value) -> Vec<Page> {
    pages(&json!({"pages": [{"id": "a.page", "title": "A", "rows": rows}]}))
}

/// The one row `more` describes, read.
fn read(kind: &str, more: Value) -> Row {
    let mut row =
        json!({"id": "a.b", "label": "B", "description": "", "initial": null, "kind": kind});
    for (key, value) in more.as_object().unwrap() {
        row[key] = value.clone();
    }
    let mut pages = page(json!([row]));
    assert_eq!(pages.len(), 1, "{kind} was not read");
    pages.remove(0).rows.remove(0)
}

#[test]
fn a_heading_is_read() {
    let Kind::Heading { trailing, icon } = read(
        "heading",
        json!({"trailing": "Now on work", "icon": "M0 0h24v24z"}),
    )
    .kind
    else {
        panic!("not a heading");
    };
    assert_eq!(trailing, "Now on work");
    assert!(icon.is_some());
    let bare = read("heading", json!({"trailing": "Auto"}));
    assert!(matches!(bare.kind, Kind::Heading { icon: None, .. }));
}

#[test]
fn meters_are_read() {
    let row = read(
        "meters",
        json!({"bars": [
            {"label": "5h", "remaining": 73, "pace": 58.3, "value": "73", "reset": "3h", "tone": "warning"},
            {"label": "7d", "remaining": 100, "added": 38, "value": "100", "reset": "7d", "tone": "bad"},
            {"label": "x", "remaining": 1.5, "value": "2", "reset": "", "tone": "none"},
        ]}),
    );
    let Kind::Meters { bars } = row.kind else {
        panic!("not meters");
    };
    assert_eq!((bars[0].remaining, bars[0].pace), (73.0, Some(58.3)));
    assert_eq!(bars[1].added, Some(38.0));
    assert_eq!(
        bars.iter().map(|bar| bar.tone).collect::<Vec<_>>(),
        [Tone::Warning, Tone::Bad, Tone::None]
    );
}

#[test]
fn actions_are_read() {
    let row = read(
        "actions",
        json!({"buttons": [
            {"id": "until_drained", "label": "Until drained", "selected": true, "enabled": true},
            {"id": "hours12", "label": "12 hours", "selected": false, "enabled": true},
            {"id": "unpin", "label": "Unpin", "selected": false, "enabled": false},
        ]}),
    );
    let Kind::Actions { buttons } = row.kind else {
        panic!("not actions");
    };
    assert!(buttons[0].selected && !buttons[1].selected);
    assert_eq!(buttons[2].id, "unpin");
    assert!(!buttons[2].enabled);
}

#[test]
fn an_action_is_read_with_and_without_its_question() {
    let button = json!({"id": "refill", "label": "Refill", "enabled": true});
    let bar = json!({"label": "7d", "remaining": 62, "value": "62", "reset": "5d", "tone": "bad"});
    let row = read(
        "action",
        json!({"button": button, "note": "by Sat", "noteTone": "warning", "confirm": {
            "title": "Refill Codex, team?", "line": "Starts over", "before": [bar], "after": [bar],
            "confirmLabel": "Refill", "held": "Not yet",
        }}),
    );
    let Kind::Action {
        note_tone,
        confirm: Some(confirm),
        ..
    } = row.kind
    else {
        panic!("not an action that asks");
    };
    assert_eq!(note_tone, Tone::Warning);
    assert_eq!(confirm.confirm_label, "Refill");
    assert_eq!(confirm.held.as_deref(), Some("Not yet"));
    let bare = read(
        "action",
        json!({"button": button, "note": "", "noteTone": "none"}),
    );
    assert!(matches!(bare.kind, Kind::Action { confirm: None, .. }));
}

#[test]
fn a_notice_is_read() {
    let row = read(
        "notice",
        json!({"text": "Can't reach quota", "tone": "bad"}),
    );
    assert!(matches!(
        row.kind,
        Kind::Notice {
            tone: Tone::Bad,
            ..
        }
    ));
}

#[test]
fn an_unknown_kind_leaves_out_only_its_page() {
    let known = json!({"id": "a.n", "label": "", "initial": null, "kind": "notice", "text": "x", "tone": "none"});
    let unknown = json!({"id": "a.h", "label": "", "initial": null, "kind": "hologram"});
    let pages = pages(&json!({"pages": [
        {"id": "a.page", "title": "A", "rows": [known]},
        {"id": "b.page", "title": "B", "rows": [known, unknown]},
        {"id": "c.page", "title": "C", "rows": [known]},
    ]}));
    let ids: Vec<_> = pages.iter().map(|page| page.id.as_str()).collect();
    assert_eq!(ids, ["a.page", "c.page"]);
}

#[test]
fn a_glyph_is_a_path_and_nothing_else() {
    assert!(Glyph::of("m4.7 15.9 4.7-2.6e-1Z").is_some());
    assert_eq!(Glyph::of(""), None);
    assert_eq!(Glyph::of("M0 0\"/><image href=\"file:///etc\""), None);
    assert_eq!(Glyph::of(&"M0 0".repeat(5000)), None);
    // A row keeps its words without a glyph it cannot draw.
    let row = read("heading", json!({"trailing": "", "icon": "<svg>"}));
    assert!(matches!(row.kind, Kind::Heading { icon: None, .. }));
}

#[test]
fn a_card_runs_until_the_next_meters_or_heading() {
    let row = |kind: &str| match kind {
        "heading" => json!({"id": "h", "label": "H", "kind": kind, "trailing": ""}),
        "meters" => json!({"id": "m", "label": "M", "kind": kind, "bars": []}),
        "actions" => json!({"id": "a", "label": "", "kind": kind, "buttons": []}),
        "action" => {
            json!({"id": "r", "label": "R", "kind": kind, "note": "", "button": {"id": "b", "label": "B"}})
        }
        "notice" => json!({"id": "n", "label": "", "kind": kind, "text": "N", "tone": "none"}),
        _ => json!({"id": "t", "label": "T", "kind": "text", "initial": ""}),
    };
    let rows: Vec<Value> = [
        "notice", "heading", "meters", "actions", "action", "meters", "notice", "heading",
        "meters", "text", "text", "action",
    ]
    .map(row)
    .into();
    assert_eq!(
        page(rows.into())[0].layout.parts,
        [
            Part::Notice(0),
            Part::Heading(1),
            Part::Card(2..5),
            Part::Card(5..7),
            Part::Heading(7),
            Part::Card(8..9),
            Part::Options(9..11),
            Part::Card(11..12),
        ]
    );
}

#[test]
fn a_quota_page_is_read_in_every_state() {
    for text in [
        include_str!("fixtures/quota-auto.json"),
        include_str!("fixtures/quota-pinned.json"),
        include_str!("fixtures/quota-waiting.json"),
        include_str!("fixtures/quota-held.json"),
        include_str!("fixtures/quota-offline.json"),
    ] {
        let pages = pages(&serde_json::from_str(text).unwrap());
        assert_eq!(pages.len(), 1);
        let cards = pages[0].layout.parts.iter();
        assert_eq!(
            cards.filter(|part| matches!(part, Part::Card(_))).count(),
            4
        );
    }
}

fn switch(id: &str, on: bool) -> Value {
    json!({"id": id, "label": "S", "description": "D", "initial": null, "kind": "action",
        "button": {"id": if on { "off" } else { "on" }, "label": "S", "enabled": true},
        "note": if on { "On" } else { "Off" }, "noteTone": "none", "on": on})
}

#[test]
fn an_action_can_be_a_switch_or_a_choice() {
    let rows = page(json!([
        switch("a.s", true),
        {"id": "a.c", "label": "C", "description": "", "initial": null, "kind": "action",
            "button": {"id": "2", "label": "C", "enabled": true}, "note": "One", "noteTone": "none",
            "choices": [{"value": "1", "label": "One"}, {"value": "2", "label": "Two"}], "picked": "1"},
        {"id": "a.p", "label": "P", "initial": null, "kind": "action", "note": "",
            "button": {"id": "p", "label": "P"}},
    ]))
    .remove(0)
    .rows;
    assert!(matches!(rows[0].kind, Kind::Action { on: Some(true), .. }));
    let Kind::Action {
        on: None,
        choices,
        picked,
        ..
    } = &rows[1].kind
    else {
        panic!("not a choice");
    };
    assert_eq!((choices.len(), picked.as_str()), (2, "1"));
    assert!(keeps_value(&rows[0]) && keeps_value(&rows[1]) && !keeps_value(&rows[2]));
}

#[test]
fn switches_group_as_options_with_the_buttons_after_them() {
    let heading = json!({"id": "h", "label": "H", "kind": "heading", "trailing": ""});
    let meters = json!({"id": "m", "label": "M", "kind": "meters", "bars": []});
    let action = json!({"id": "r", "label": "R", "kind": "action", "note": "", "button": {"id": "b", "label": "B"}});
    let rows = json!([
        heading,
        switch("a", true),
        switch("b", false),
        action,
        heading,
        action,
        heading,
        meters,
        switch("c", true),
    ]);
    assert_eq!(
        page(rows)[0].layout.parts,
        [
            Part::Heading(0),
            Part::Options(1..4),
            Part::Heading(4),
            Part::Card(5..6),
            Part::Heading(6),
            Part::Card(7..9),
        ]
    );
}

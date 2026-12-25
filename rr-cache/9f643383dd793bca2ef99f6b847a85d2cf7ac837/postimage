use serde_json::{Value, json};

use super::{ThemeFile, apps_section, camel, settles, unreadable};
use crate::contributed;
use crate::spring::SpringParams;
use crate::palette::Palette;
use crate::theme::{
    AccentRule, Case, DENIAL, Fill, Glyphs, Ink, Label, LabelPlace, MarkGround, Metric, PictureMark,
    Surfaces, Theme, Tier,
};

fn parse(file: &Value) -> Result<ThemeFile, String> {
    ThemeFile::parse("dusk", file.to_string().as_bytes())
        .map(|file| file.apps.expect("a section"))
        .map_err(|refused| refused.log)
}

fn with_apps(apps: Value) -> Result<ThemeFile, String> {
    parse(&json!({"format": 1, "id": "dusk", "name": "Dusk", "apps": apps}))
}

fn theme(apps: Value) -> &'static Theme {
    with_apps(apps).unwrap().leak()
}

/// Denial's own values under the test file's id.
const PLAIN: Theme = Theme {
    id: "dusk",
    ..DENIAL
};

#[test]
fn what_is_left_out_is_denial_s_at_any_depth() {
    assert_eq!(theme(json!({})), &PLAIN);
    let mut expected = PLAIN;
    expected.space.group_gap.touch = 20.0;
    expected.timing.control.damping = 50.0;
    let given = theme(json!({
        "space": {"groupGap": {"touch": 20}},
        "timing": {"control": {"damping": 50}},
    }));
    assert_eq!(given, &expected);
}

#[test]
fn each_kind_of_value_is_read() {
    let given = theme(json!({
        "dark": {"canvas": "#14171D", "raised": "#ff22262d"},
        "light": {},
        "states": {
            "control": {"kind": "tier", "tier": "control"},
            "pressed": {"kind": "ink"},
            "hover": {"kind": "ink", "alpha": 0.1},
            "picked": "clear",
            "quantity": {"kind": "secondary"},
        },
        "sizes": {"target": {"touch": 48, "pointer": 36}, "knob": 24.5},
        "elevation": {"rowDividers": false},
        "timing": {"slide": 250},
        "accent": {"kind": "floor", "ratio": 4.5},
        "accents": [{"name": "Mist", "color": "#A9BFD8"}],
        "fonts": ["Inter"],
    }));
    assert_eq!((given.dark.canvas, given.dark.raised), (0x14171D, 0x22262D));
    assert_eq!(given.states.control, Fill::Tier(Tier::Control));
    assert_eq!(given.states.pressed, DENIAL.states.pressed);
    assert_eq!(given.states.hover, Fill::Ink(0.1));
    assert_eq!(given.states.picked, Fill::Clear);
    assert_eq!(given.states.quantity, Fill::Secondary);
    assert_eq!(given.sizes.target, Metric::new(48.0, 36.0));
    assert_eq!(given.sizes.knob, Metric::same(24.5));
    assert!(!given.elevation.row_dividers);
    assert_eq!(given.timing.slide, 250);
    assert_eq!(given.accent, AccentRule::Floor { ratio: 4.5 });
    assert_eq!(given.accents, [("Mist", 0xFFA9BFD8)]);
    assert_eq!(given.fonts, ["Inter"]);
}

#[test]
fn one_wrong_field_refuses_the_section_and_is_named() {
    for (apps, field) in [
        (json!([]), "apps"),
        (json!(null), "apps"),
        (json!({"space": 6}), "apps.space"),
        (json!({"space": {"gutter": "6"}}), "apps.space.gutter"),
        (json!({"space": {"gutter": null}}), "apps.space.gutter"),
        (json!({"space": {"gutter": -1}}), "apps.space.gutter"),
        (
            json!({"sizes": {"knob": {"touch": -2}}}),
            "apps.sizes.knob.touch",
        ),
        (json!({"sizes": {"knob": true}}), "apps.sizes.knob"),
        (json!({"typeScale": {"title": 0}}), "apps.typeScale.title"),
        (json!({"appTextRatio": 0}), "apps.appTextRatio"),
        (
            json!({"dark": {"shadowAlpha": 1.5}, "light": {}}),
            "apps.dark.shadowAlpha",
        ),
        (
            json!({"dark": {"canvas": "22211F"}, "light": {}}),
            "apps.dark.canvas",
        ),
        (
            json!({"dark": {"canvas": "#22211"}, "light": {}}),
            "apps.dark.canvas",
        ),
        (
            json!({"dark": {"canvas": "#+2211F"}, "light": {}}),
            "apps.dark.canvas",
        ),
        (
            json!({"dark": {"canvas": "#8022211F"}, "light": {}}),
            "apps.dark.canvas",
        ),
        (
            json!({"dark": {"canvas": 0x22211F}, "light": {}}),
            "apps.dark.canvas",
        ),
        (json!({"timing": {"slide": 2.5}}), "apps.timing.slide"),
        (json!({"timing": {"slide": -1}}), "apps.timing.slide"),
        (
            json!({"elevation": {"rowDividers": 1}}),
            "apps.elevation.rowDividers",
        ),
        (json!({"states": {"hover": "glow"}}), "apps.states.hover"),
        (
            json!({"states": {"hover": {"alpha": 0.1}}}),
            "apps.states.hover",
        ),
        // Denial picks with the accent, so there is no ink of its own.
        (json!({"states": {"picked": "ink"}}), "apps.states.picked"),
        (json!({"accent": {"kind": "floor"}}), "apps.accent"),
        (
            json!({"accent": {"kind": "floor", "ratio": 0}}),
            "apps.accent.ratio",
        ),
        (
            json!({"pictureMark": {"ground": {"kind": "dark", "tier": "canvas"}}}),
            "apps.pictureMark.ground",
        ),
        (json!({"accents": [{"name": "Mist"}]}), "apps.accents.0"),
        (json!({"fonts": "Inter"}), "apps.fonts"),
        (json!({"fonts": ["Inter", 1]}), "apps.fonts.1"),
        (json!({"fonts": ["theme-font-3f"]}), "apps.fonts.0"),
        (json!({"fonts": ["Inter", " Theme-Icons-0"]}), "apps.fonts.1"),
    ] {
        let error = with_apps(apps.clone()).expect_err(&apps.to_string());
        assert!(
            error.starts_with(&format!("{field}: ")),
            "{apps}: {error:?} does not name {field}"
        );
    }
    let endless = br#"{"format": 1, "id": "dusk", "apps": {"space": {"gutter": 1e999}}}"#;
    assert!(ThemeFile::parse("dusk", endless).is_err());
}

#[test]
fn an_unknown_field_is_named_and_ignored() {
    let file = with_apps(json!({
        "glow": 1,
        "space": {"gutter": 8, "groupgap": 9},
        "states": {"hover": {"kind": "clear", "soft": true}},
    }))
    .unwrap();
    let mut unknown = file.unknown.clone();
    unknown.sort();
    assert_eq!(
        unknown,
        ["apps.glow", "apps.space.groupgap", "apps.states.hover.soft"]
    );
    assert_eq!(file.leak().space.gutter.touch, 8.0);
}

#[test]
fn the_shell_s_section_does_not_matter_here() {
    for shell in ["null", "[1, 2]", r#"{"gutter": "wrong"}"#, "1e999"] {
        let file = format!(r#"{{"format": 1, "id": "dusk", "shell": {shell}, "apps": {{}}}}"#);
        let theme = ThemeFile::parse("dusk", file.as_bytes())
            .expect(shell)
            .apps
            .unwrap();
        assert_eq!(theme.leak(), &PLAIN);
    }
}

#[test]
fn a_file_without_the_section_is_not_an_empty_one() {
    let shell_only = br#"{"format": 1, "id": "dusk", "shell": {}}"#;
    assert!(ThemeFile::parse("dusk", shell_only).unwrap().apps.is_none());
    assert_eq!(theme(json!({})), &PLAIN);
}

#[test]
fn a_file_of_another_format_or_id_is_refused() {
    for file in [
        json!({"id": "dusk"}),
        json!({"format": 2, "id": "dusk"}),
        json!({"format": "1", "id": "dusk"}),
        json!({"format": 1}),
        json!({"format": 1, "id": "dawn"}),
        json!({"format": 1, "id": 7}),
        json!([]),
    ] {
        assert!(parse(&file).is_err(), "{file}");
    }
    assert!(ThemeFile::parse("dusk", b"").is_err());
    assert!(ThemeFile::parse("dusk", br#"{"format": 1, "id": "dusk""#).is_err());
}

/// The section `theme` is written as, read back from text.
fn read_back(theme: &Theme) -> &'static Theme {
    let section = serde_json::to_string_pretty(&apps_section(theme)).unwrap();
    let file = format!(
        r#"{{"format": 1, "id": "{}", "apps": {section}}}"#,
        theme.id
    );
    let file = ThemeFile::parse(theme.id, file.as_bytes())
        .unwrap()
        .apps
        .unwrap();
    assert!(file.unknown.is_empty(), "{:?}", file.unknown);
    assert!(file.is(theme));
    file.leak()
}

/// Denial's own, and whatever theme this build has compiled in.
#[test]
fn a_compiled_theme_written_out_reads_back_the_same() {
    for theme in std::iter::once(&DENIAL).chain(contributed::THEMES.iter().copied()) {
        assert_eq!(read_back(theme), theme);
    }
    let mut other = Theme {
        id: "dusk",
        accent: AccentRule::Floor { ratio: 4.5 },
        accents: &[("Mist", 0xFFA9BFD8)],
        fonts: &["Inter"],
        ..DENIAL
    };
    other.space.gutter = Metric::same(crate::theme::shell_length(22.0, 1.25));
    other.states.picked = Fill::Tier(Tier::Raised);
    other.states.segment_track = Fill::Clear;
    other.states.quantity = Fill::Secondary;
    other.picture_mark = PictureMark {
        disc: Metric::new(30.0, 18.0),
        ground: MarkGround::Dark {
            tier: Tier::Raised,
            alpha: 0.77,
        },
    };
    other.timing.control = SpringParams::new(700.0, 39.0);
    assert_eq!(read_back(&other), &other);
}

/// A field a theme gains must be one a file can give: each name `Theme`
/// prints is in the section it is written as.
#[test]
fn every_field_of_a_theme_is_in_the_file() {
    fn keys(value: &Value, into: &mut Vec<String>) {
        if let Some(object) = value.as_object() {
            for (key, value) in object {
                into.push(key.clone());
                keys(value, into);
            }
        }
    }
    let mut written = Vec::new();
    keys(&apps_section(&DENIAL), &mut written);
    for line in format!("{DENIAL:#?}").lines() {
        let Some((name, _)) = line.trim().split_once(": ") else {
            continue;
        };
        // A shadow's and a theme's own; a metric is one number when it can.
        if ["id", "touch", "pointer"].contains(&name) {
            continue;
        }
        assert!(
            written.contains(&camel(name)),
            "{name} is not in the file: add it to tokens!"
        );
    }
}

/// The ranges both readers of a theme file share, both ends in them.
#[test]
fn a_number_may_be_at_either_end_of_its_range() {
    // Denial's spring, 900 and 60, settles down to a stiffness of 59 and with
    // a damping from 2 to 901; the caps on both are tested below.
    for (name, field, least, most) in [
        ("length", "/space/gutter", 0.0, 10_000.0),
        ("text size", "/typeScale/title", 1.0, 200.0),
        ("share", "/dark/shadowAlpha", 0.0, 1.0),
        ("contrast", "/accent/ratio", 1.0, 21.0),
        ("text ratio", "/appTextRatio", 0.25, 4.0),
        ("stiffness", "/timing/control/stiffness", 59.0, 10_000.0),
        ("damping", "/timing/control/damping", 2.0, 901.0),
        ("duration", "/timing/slide", 0.0, 60_000.0),
        ("weight", "/weights/strong", 1.0, 1_000.0),
    ] {
        let with = |number: f64| {
            let mut apps = apps_section(&DENIAL);
            apps["accent"] = json!({"kind": "floor", "ratio": 4.5});
            *apps.pointer_mut(field).unwrap() = json!(number);
            with_apps(apps)
        };
        for good in [least, most] {
            assert!(with(good).is_ok(), "{name} {good}");
        }
        for bad in [least - 0.01, most * 1.001] {
            assert!(with(bad).is_err(), "{name} {bad}");
        }
    }
    // Above zero as an app holds it, not only as the file writes it.
    assert!(with_apps(json!({"timing": {"control": {"damping": 1e-300}}})).is_err());
}

#[test]
fn a_whole_number_may_have_a_point() {
    let file = br#"{"format": 1.0, "id": "dusk", "apps": {"timing": {"slide": 90.0}}}"#;
    let file = ThemeFile::parse("dusk", file).unwrap().apps.unwrap();
    assert_eq!(file.leak().timing.slide, 90);
}

#[test]
fn unknown_fields_beside_the_sections_are_named_too() {
    let file = json!({"format": 1, "id": "dusk", "name": "Dusk", "author": "x",
        "shell": {"glow": 1}, "apps": {"mist": 2}});
    assert_eq!(parse(&file).unwrap().unknown, ["author", "apps.mist"]);
    // What is wrong with the icons leaves out the icons alone.
    for icons in [json!({"stroke": 9}), json!([1]), json!(null)] {
        let file = json!({"format": 1, "id": "dusk", "icons": icons, "apps": {}});
        assert!(parse(&file).unwrap().unknown.is_empty());
    }
    let file = json!({"format": 1, "id": "dusk", "icons": {"stroke": 1, "plates": true},
        "surfaces": "opaque", "suggests": {}, "apps": {}});
    assert_eq!(parse(&file).unwrap().unknown, ["icons.plates"]);
}

#[test]
fn what_a_line_quotes_is_cut_and_on_one_line() {
    let long = format!("a\n{}", "é".repeat(500));
    let text = json!(long).to_string();
    let error = ThemeFile::parse("dusk", text.as_bytes()).unwrap_err().log;
    assert_eq!(error, "not an object");
    let refused = [
        json!({"format": long, "id": "dusk"}),
        json!({"format": 1, "id": long}),
    ];
    for file in refused {
        let error = parse(&file).unwrap_err();
        assert!(
            error.chars().count() < 140 && !error.contains('\n'),
            "{error}"
        );
    }
    let unknown = with_apps(json!({long.clone(): 1})).unwrap().unknown;
    assert!(unknown[0].chars().count() <= 85, "{unknown:?}");
    assert!(!unknown[0].contains('\n'), "{unknown:?}");
}

/// Whatever a file holds, reading it ends in a theme or in a refusal.
#[test]
fn a_broken_file_is_refused_and_nothing_else() {
    let nest = |depth| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let file = |apps: &str| format!(r#"{{"format": 1, "id": "dusk", "apps": {apps}}}"#);
    let marked = format!("\u{feff}{}", file("{}"));
    for bad in [
        marked,
        file(&nest(500_000)),
        file(&format!(r#"{{"x": {}}}"#, nest(200))),
    ] {
        assert!(ThemeFile::parse("dusk", bad.as_bytes()).is_err());
    }
    let whole = file(&apps_section(&DENIAL).to_string()).into_bytes();
    assert!(ThemeFile::parse("dusk", &whole).is_ok());
    for at in 0..whole.len() {
        assert!(
            ThemeFile::parse("dusk", &whole[..at]).is_err(),
            "cut at {at}"
        );
        for byte in [0, b'"', b'9'] {
            let mut changed = whole.clone();
            changed[at] = byte;
            let _ = ThemeFile::parse("dusk", &changed);
        }
    }
}

#[test]
fn a_spring_that_does_not_settle_refuses_the_section() {
    let with = |control: Value| with_apps(json!({"timing": {"control": control}}));
    for (stiffness, damping, good) in [
        // Below critical damping the rate is half the damping.
        (10_000.0, 2.0, true),
        (10_000.0, 1.999, false),
        // Critical damping at the rate of 1, and beside it.
        (1.0, 2.0, true),
        (1.001, 2.0, true),
        (0.999, 2.0, false),
        (1.0, 1.999, false),
        // Above it, the reviewer's case and the last one that settles.
        (999.0, 1_000.0, true),
        (998.999, 1_000.0, false),
        (1.0, 1_000.0, false),
        // The caps.
        (10_000.0, 1_000.0, true),
        (10_001.0, 1_000.0, false),
        (10_000.0, 1_001.0, false),
    ] {
        let read = with(json!({"stiffness": stiffness, "damping": damping}));
        assert_eq!(read.is_ok(), good, "{stiffness}, {damping}: {read:?}");
    }
    // One of the two, beside Denial's 900 and 60.
    for (control, good) in [
        (json!({"damping": 901}), true),
        (json!({"damping": 902}), false),
        (json!({"damping": 1}), false),
        (json!({"stiffness": 59}), true),
        (json!({"stiffness": 58}), false),
    ] {
        assert_eq!(with(control.clone()).is_ok(), good, "{control}");
    }
    let refused = with(json!({"stiffness": 1})).unwrap_err();
    assert!(refused.starts_with("apps.timing.control: "), "{refused}");
}

/// `settles` against the slowest decay rate itself, with the difference of
/// c and √(c² - 4k) taken as 4k over their sum.
#[test]
fn a_spring_settles_when_its_slowest_rate_is_one() {
    for damping in 1..=2_000 {
        let c = f64::from(damping) / 2.0;
        for off in [-0.25, -0.001, 0.001, 0.25] {
            for k in [c - 1.0 + off, c * c / 4.0 + off, 10_000.0 + off] {
                let rate = match c * c < 4.0 * k {
                    true => c / 2.0,
                    false => 2.0 * k / (c + (c * c - 4.0 * k).sqrt()),
                };
                let spring = SpringParams::new(k as f32, c as f32);
                assert_eq!(settles(spring), rate >= 1.0, "{k}, {c}: {rate}");
            }
        }
    }
}

#[test]
fn text_that_does_not_read_refuses_the_section() {
    let with = |palette: Value| {
        // Both appearances are checked, one as the other.
        let dark = with_apps(json!({"dark": palette, "light": {}}));
        let light = with_apps(json!({"dark": {}, "light": palette}));
        [dark, light].map(|file| file.map(|_| ()).err())
    };
    let ink = |foreground: &str, secondary: &str| {
        json!({"canvas": "#000000", "raised": "#000000", "control": "#000000",
            "panel": "#000000", "foreground": foreground, "secondary": secondary,
            "tertiary": "#5A5A5A", "error": "#C00000", "success": "#007000"})
    };
    let but = |field: &str, ink_of: &str| {
        let mut palette = ink("#757575", "#5A5A5A");
        palette[field] = json!(ink_of);
        palette
    };
    // On black, #757575 is 4.56:1 and #747474 4.49; #5A5A5A is 3.05 and
    // #585858 2.95.
    assert_eq!(with(ink("#757575", "#5A5A5A")), [None, None]);
    for (palette, text) in [
        (ink("#747474", "#5A5A5A"), "foreground on canvas is 4.49:1"),
        (ink("#757575", "#585858"), "secondary on canvas is 2.95:1"),
        // What is wrong must be readable too: a dark red on black is not.
        (but("tertiary", "#585858"), "tertiary on canvas is 2.95:1"),
        (but("error", "#B00000"), "error on canvas is 2."),
        (but("success", "#005000"), "success on canvas is 2."),
    ] {
        let [dark, light] = with(palette).map(Option::unwrap);
        assert!(dark.starts_with(&format!("apps.dark: {text}")), "{dark}");
        assert!(light.starts_with(&format!("apps.light: {text}")), "{light}");
    }
    // Each surface counts, not the ground alone.
    for surface in ["canvas", "raised", "control", "panel"] {
        let [dark, _] = with(json!({surface: "#F2F1EF"}));
        assert!(dark.unwrap().contains(&format!("on {surface}")));
    }
    for palette in [&DENIAL.dark, &DENIAL.light] {
        assert_eq!(unreadable(palette), None);
    }
}

/// The least contrast of each ink that must read, over every surface.
fn least(palette: &Palette) -> [f32; 3] {
    let grounds = [palette.canvas, palette.raised, palette.control, palette.panel];
    [palette.tertiary, palette.error, palette.success].map(|ink| {
        let ratios = grounds.map(|ground| crate::contrast(ink, ground));
        ratios.into_iter().fold(f32::MAX, f32::min)
    })
}

#[test]
fn denial_s_quiet_inks_and_those_of_a_result_read() {
    for (name, palette) in [("dark", &DENIAL.dark), ("light", &DENIAL.light)] {
        let [tertiary, error, success] = least(palette);
        println!("denial {name}: tertiary {tertiary:.2}, error {error:.2}, success {success:.2}");
        assert!(tertiary.min(error).min(success) >= 3.0, "{name}");
    }
}

#[test]
fn surfaces_are_opaque_glass_or_the_user_s_choice() {
    let surfaces = |section: &str, value: Value| {
        let file = json!({"format": 1, "id": "dusk", "surfaces": value, section: {}});
        let file = ThemeFile::parse("dusk", file.to_string().as_bytes());
        file.map(|file| file.surfaces)
            .map_err(|refused| refused.log)
    };
    // For the whole theme, whichever section it has.
    for section in ["shell", "apps"] {
        assert_eq!(
            surfaces(section, json!("opaque")),
            Ok(Some(Surfaces::Opaque))
        );
        assert_eq!(surfaces(section, json!("glass")), Ok(Some(Surfaces::Glass)));
        assert_eq!(surfaces(section, json!(null)), Ok(None));
        for wrong in [json!("blur"), json!(true)] {
            let refused = surfaces(section, wrong).unwrap_err();
            assert_eq!(refused, "surfaces: not opaque or glass");
        }
    }
    // In a section, as it was, it is a field no theme has.
    let old = with_apps(json!({"surfaces": "opaque"})).unwrap();
    assert_eq!(old.unknown, ["apps.surfaces"]);
}

#[test]
fn a_file_may_suggest_an_accent() {
    let accent = |suggests: Value| {
        let file = json!({"format": 1, "id": "dusk", "suggests": suggests, "apps": {}});
        ThemeFile::parse("dusk", file.to_string().as_bytes()).map(|file| file.accent)
    };
    assert_eq!(
        accent(json!({"accent": "#C7B7FA"})).unwrap(),
        Some(0xC7B7FA)
    );
    assert_eq!(accent(json!({})).unwrap(), None);
    assert_eq!(accent(json!({"accent": null})).unwrap(), None);
    for wrong in [json!({"accent": "lavender"}), json!([])] {
        let refused = accent(wrong).unwrap_err();
        assert!(refused.log.starts_with("suggests"), "{refused:?}");
    }
}

/// What the page of themes says of a file that does not work.
#[test]
fn a_refusal_has_one_plain_line() {
    let apps =
        |apps: Value| json!({"format": 1, "id": "dusk", "name": "Dusk", "apps": apps}).to_string();
    for (file, name, reason) in [
        (
            "{\n\n  \"format\" 1}".to_owned(),
            None,
            "not valid JSON, line 3",
        ),
        ("[]".to_owned(), None, "not a theme file"),
        (json!({"id": "dusk"}).to_string(), None, "not a theme file"),
        (
            json!({"format": 2, "id": "dusk"}).to_string(),
            None,
            "made for another version of Denial",
        ),
        (
            json!({"format": 1, "id": "dawn"}).to_string(),
            None,
            "its id is not its file's name",
        ),
        (apps(json!({"dark": {}})), Some("Dusk"), "no light colours"),
        (apps(json!({"light": {}})), Some("Dusk"), "no dark colours"),
        (
            apps(json!({"dark": {"foreground": "#22211F"}, "light": {}})),
            Some("Dusk"),
            "text too close to its background",
        ),
        (
            apps(json!({"space": {"gutter": -1}})),
            Some("Dusk"),
            "space.gutter has a value that does not work",
        ),
    ] {
        let refused = ThemeFile::parse("dusk", file.as_bytes()).unwrap_err();
        assert_eq!(refused.reason, reason, "{file}");
        assert_eq!(refused.name.as_deref(), name, "{file}");
    }
}

#[test]
fn the_parts_apps_share_are_read_and_denial_s_are_as_they_were() {
    let given = theme(json!({"parts": {
        "roles": true,
        "label": {"place": "above", "case": "sentence", "ink": "tertiary"},
        "place": {"kind": "tier", "tier": "control"},
        "unread": {"kind": "ink", "alpha": 1},
    }}));
    let parts = &given.parts;
    let label = Label {
        place: LabelPlace::Above,
        case: Case::Sentence,
        ink: Ink::Tertiary,
    };
    assert_eq!((parts.roles, parts.label), (true, label));
    assert_eq!(parts.place, Fill::Tier(Tier::Control));
    assert_eq!(parts.unread, Fill::Ink(1.0));
    assert_eq!(parts.action, DENIAL.parts.action);
    assert_eq!(parts.secondary, DENIAL.states.control);
    assert_eq!(given.components.glyphs, Glyphs::Plate);
    let bare = theme(json!({"components": {"glyphs": "bare"}}));
    assert_eq!(bare.components.glyphs, Glyphs::Bare);
    let refused = with_apps(json!({"parts": {"label": {"case": "capital"}}})).unwrap_err();
    assert!(refused.starts_with("apps.parts.label.case: "), "{refused}");
}

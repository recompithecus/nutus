//! The apps' themes as JSON for the UI sheet (denial `tools/ui-sheet`):
//! every value read from `denial_look::theme::THEMES` and `Look`, nothing
//! typed in by hand.
//!
//! `cargo run --manifest-path tools/ui-sheet/Cargo.toml -- CATALOG OUT.json`
//! CATALOG is Settings' `apps/settings/src/catalog.rs`, whose `ACCENTS`
//! are the presets the accent choice offers; OUT gets the JSON.

use denial_look::palette::Palette;
use denial_look::theme::{Fill, Input, Metric, THEMES, Theme};
use denial_look::{APP_ZOOM, Look, contrast};
use serde_json::{Value, json};

/// The user's layer every theme is drawn under (Simon's settings).
const ROUNDNESS: f64 = 1.2;
const USER_ACCENT: u32 = 0xFFD0BCFF;

fn hex(rgb: u32) -> String {
    format!("#{:06x}", rgb & 0xFF_FFFF)
}

fn round3(value: f32) -> f64 {
    (value as f64 * 1000.0).round() / 1000.0
}

/// A length in app units and in shell lp, for both inputs.
fn metric(m: Metric) -> Value {
    json!({
        "touch": round3(m.touch), "pointer": round3(m.pointer),
        "touchLp": round3(m.touch * APP_ZOOM), "pointerLp": round3(m.pointer * APP_ZOOM),
    })
}

fn palette(p: &Palette) -> Value {
    json!({
        "canvas": hex(p.canvas), "raised": hex(p.raised), "control": hex(p.control),
        "foreground": hex(p.foreground), "secondary": hex(p.secondary),
        "tertiary": hex(p.tertiary), "panel": hex(p.panel),
        "separator": hex(p.separator), "separatorAlpha": round3(p.separator_alpha),
        "error": hex(p.error), "success": hex(p.success),
        "shadowAlpha": round3(p.shadow_alpha), "edgeAlpha": round3(p.edge_alpha),
    })
}

fn fill(f: Fill) -> Value {
    match f {
        Fill::Clear => json!({"kind": "clear"}),
        Fill::Ink(alpha) => json!({"kind": "ink", "alpha": round3(alpha)}),
        Fill::Secondary => json!({"kind": "secondary"}),
        Fill::Tier(tier) => json!({"kind": "tier", "tier": format!("{tier:?}").to_lowercase()}),
        Fill::Accent => json!({"kind": "accent"}),
    }
}

fn settings(theme: &Theme, light: bool, argb: u32) -> Value {
    json!({"appearance": {
        "theme": theme.id,
        "colorSchemePreference": if light { "preferLight" } else { "preferDark" },
        "accentSource": "custom",
        "customAccentColor": argb,
        "interfaceCornerRadiusScale": ROUNDNESS,
        "transparencyMode": "off",
    }})
}

/// The accent `theme` paints with for each chosen colour, with the
/// contrasts its floor is checked against.
fn accents(theme: &Theme, light: bool, chosen: &[(String, u32)]) -> Value {
    let rows: Vec<Value> = chosen
        .iter()
        .map(|(name, argb)| {
            let look = Look::from_settings(&settings(theme, light, *argb));
            json!({
                "name": name, "chosen": hex(*argb), "accent": hex(look.accent),
                "onAccent": hex(look.on_accent), "accentText": hex(look.accent_text),
                "onControl": round3(contrast(look.accent, look.palette.control)),
                "onAccentContrast": round3(contrast(look.on_accent, look.accent)),
                "chroma": round3(chroma(*argb)),
                "moved": look.accent != (*argb & 0xFF_FFFF),
            })
        })
        .collect();
    Value::Array(rows)
}

/// (max − min) of R, G, B over 255: the spec's cap on a preset's strength.
fn chroma(argb: u32) -> f32 {
    let c = [(argb >> 16) & 0xFF, (argb >> 8) & 0xFF, argb & 0xFF];
    (*c.iter().max().unwrap() - *c.iter().min().unwrap()) as f32 / 255.0
}

fn radii(theme: &Theme) -> Value {
    let look = Look::from_settings(&settings(theme, false, USER_ACCENT));
    let touch = look.group_radius_for(Input::Touch);
    let pointer = look.group_radius_for(Input::Pointer);
    let r = &theme.radii;
    json!({
        "base": round3(r.base), "baseLp": round3(r.base * APP_ZOOM),
        "groupInset": round3(r.group_inset), "groupShare": round3(r.group_share),
        "nestedShare": round3(r.nested_share), "min": round3(r.min),
        "pointerShare": round3(r.pointer_share),
        "groupTouchLp": round3(touch * APP_ZOOM), "groupPointerLp": round3(pointer * APP_ZOOM),
        "nestedTouchLp": round3(look.nested(touch, touch) * APP_ZOOM),
        "nestedPointerLp": round3(look.nested(pointer, pointer) * APP_ZOOM),
    })
}

fn theme_json(theme: &Theme, chosen: &[(String, u32)]) -> Value {
    let (s, z, t) = (&theme.states, &theme.sizes, &theme.timing);
    let sp = &theme.space;
    json!({
        "id": theme.id,
        "palettes": {"dark": palette(&theme.dark), "light": palette(&theme.light)},
        "states": {
            "control": fill(s.control), "pressed": fill(s.pressed), "hover": fill(s.hover),
            "selected": fill(s.selected), "picked": fill(s.picked),
            "segmentTrack": fill(s.segment_track), "quantity": fill(s.quantity),
            "veil": fill(s.veil), "disabled": round3(s.disabled),
        },
        "type": {
            "display": metric(theme.type_scale.display), "heading": metric(theme.type_scale.heading),
            "title": metric(theme.type_scale.title), "body": metric(theme.type_scale.body),
            "caption": metric(theme.type_scale.caption),
        },
        "weights": {"regular": theme.weights.regular, "medium": theme.weights.medium,
                    "strong": theme.weights.strong},
        "space": {
            "gutter": round3(sp.gutter), "edge": metric(sp.edge), "edgeTight": metric(sp.edge_tight),
            "narrow": metric(sp.narrow), "groupGap": metric(sp.group_gap), "inset": metric(sp.inset),
            "insetY": metric(sp.inset_y), "labelAbove": metric(sp.label_above),
            "labelBelow": metric(sp.label_below), "pageTop": metric(sp.page_top),
            "gapGlyph": metric(sp.gap_glyph), "gapLine": metric(sp.gap_line),
            "gapControl": metric(sp.gap_control), "panelPad": metric(sp.panel_pad),
            "highlight": metric(sp.highlight), "rowFloor": metric(sp.row_floor),
        },
        "sizes": {
            "target": metric(z.target), "glyph": metric(z.glyph), "plate": metric(z.plate),
            "chevron": metric(z.chevron), "switchWidth": metric(z.switch_width),
            "switchHeight": metric(z.switch_height), "knob": metric(z.knob), "rail": metric(z.rail),
            "thumb": metric(z.thumb), "sliderHit": metric(z.slider_hit), "segment": metric(z.segment),
            "field": metric(z.field), "bar": metric(z.bar), "dot": metric(z.dot),
            "option": metric(z.option),
        },
        "radii": radii(theme),
        "elevation": {
            "islandShadow": theme.elevation.island_shadow,
            "floating": {"offset": metric(theme.elevation.floating.offset),
                         "blur": metric(theme.elevation.floating.blur),
                         "alpha": round3(theme.elevation.floating.alpha)},
            "hairline": round3(theme.elevation.hairline),
            "rowDividers": theme.elevation.row_dividers,
        },
        "timing": {
            "out": t.out, "arrive": t.arrive, "slide": t.slide, "dim": t.dim,
            "dimAlpha": round3(t.dim_alpha), "fade": t.fade, "pressHold": t.press_hold,
            "quick": t.quick, "settle": t.settle, "launch": t.launch,
            "control": {"stiffness": t.control.stiffness, "damping": t.control.damping},
        },
        "accentRule": format!("{:?}", theme.accent),
        "fonts": theme.fonts,
        "accents": {"dark": accents(theme, false, chosen), "light": accents(theme, true, chosen)},
    })
}

/// The `ACCENTS` table of Settings' catalog: `("Name", 0xAARRGGBB),` lines.
fn presets(catalog: &str) -> Vec<(String, u32)> {
    let start = catalog.find("pub const ACCENTS").expect("catalog has no ACCENTS");
    let block = &catalog[start..];
    let block = &block[..block.find("];").expect("ACCENTS is not closed")];
    block
        .lines()
        .filter_map(|line| {
            let line = line.trim().strip_prefix("(\"")?;
            let (name, rest) = line.split_once("\",")?;
            let digits = rest.trim().trim_end_matches("),").trim_start_matches("0x");
            Some((name.to_owned(), u32::from_str_radix(digits, 16).ok()?))
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [catalog, out] = args.as_slice() else {
        eprintln!("usage: ui_sheet_tokens CATALOG OUT.json");
        std::process::exit(2);
    };
    let catalog = std::fs::read_to_string(catalog).expect("read the catalog");
    let presets = presets(&catalog);
    assert!(presets.len() >= 6, "found {} presets in ACCENTS", presets.len());
    let mut chosen = vec![("Your accent".to_owned(), USER_ACCENT)];
    chosen.extend(presets.iter().cloned());
    let json = json!({
        "appZoom": APP_ZOOM,
        "user": {"interfaceCornerRadiusScale": ROUNDNESS, "customAccentColor": hex(USER_ACCENT),
                 "transparencyMode": "off"},
        "presets": presets.iter().map(|(name, argb)| json!({"name": name, "argb": format!("#{argb:08x}")}))
            .collect::<Vec<_>>(),
        "themes": THEMES.iter().map(|theme| theme_json(theme, &chosen)).collect::<Vec<_>>(),
    });
    std::fs::write(out, serde_json::to_string_pretty(&json).unwrap()).expect("write the JSON");
}

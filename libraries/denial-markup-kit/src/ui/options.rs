//! The current tool's options, or the selected mark's: what the options
//! group, the Style popover and the text bar show, and how one looks.

use denial_look::{Look, PRESSED_FILL};
use denial_look_gpui::{Icon, color, solid};
use gpui::{AnyElement, Div, FontWeight, IntoElement, div, prelude::*, px};

use super::icons::{Glyph, glyph};
use super::host::Shows;
use super::ops::{FindOpt, Values};
use crate::doc::RedactMode;
use crate::style::{Aspect, INKS, SIZE_NAMES, STRENGTH_NAMES, Tool, WIDTH_NAMES, ink};

/// A name under an icon: the size of the names in Calls' tab bar, and its
/// line.
const LABEL_TEXT: f32 = 11.0;
const LABEL_LINE: f32 = 14.0;
/// Between an icon and the name under it, as in Calls' tab bar.
pub const LABEL_GAP: f32 = 2.0;
/// An icon with its name under it, as Calls' tabs have it; alone, an icon
/// is 24 u, as in Camera's bars.
pub const NAMED_ICON: f32 = 20.0;

/// A tool's or an option's name under its icon, on one line.
pub fn label(word: &'static str) -> Div {
    div().text_size(px(LABEL_TEXT)).font_weight(FontWeight::MEDIUM).line_height(px(LABEL_LINE)).whitespace_nowrap().child(word)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Opt {
    Swatch(usize),
    /// The colour, as one button that opens the palette.
    Colour,
    Width(usize),
    /// One width button that steps through the three.
    WidthCycle,
    Size(usize),
    Filled,
    Label,
    Mode(RedactMode),
    Strength(usize),
    Aspect(Aspect),
    Reset,
    Trash,
    /// When the selected mark shows: opens Whole clip, From here, Until here.
    Shows,
    /// Auto-redact: find private details in the picture and offer them.
    Find,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptItem {
    pub opt: Opt,
    /// Shows as chosen: a pressed-fill pill, or a swatch's ring.
    pub on: bool,
    /// An option with a name under its icon: wider in a row.
    pub wide: bool,
}

impl OptItem {
    fn new(opt: Opt, on: bool) -> Self {
        Self { opt, on, wide: matches!(opt, Opt::Mode(_) | Opt::Aspect(_) | Opt::Reset | Opt::Shows | Opt::Find) }
    }

    pub fn label(&self, v: &Values) -> String {
        match self.opt {
            Opt::Swatch(i) => INKS[i].name.into(),
            Opt::Colour => format!("Colour: {}", INKS[v.color.min(5)].name),
            Opt::Width(i) => WIDTH_NAMES[i].into(),
            Opt::WidthCycle => format!("Width: {}", WIDTH_NAMES[v.width.min(2)]),
            Opt::Size(i) => SIZE_NAMES[i].into(),
            Opt::Filled => (if v.filled { "Filled" } else { "Outline" }).into(),
            Opt::Label => (if v.label { "Label" } else { "Plain" }).into(),
            Opt::Mode(RedactMode::Pixelate) => "Pixelate".into(),
            Opt::Mode(RedactMode::Blur) => "Blur".into(),
            Opt::Strength(i) => STRENGTH_NAMES[i].into(),
            Opt::Aspect(Aspect::Free) => "Free".into(),
            Opt::Aspect(Aspect::Original) => "Original".into(),
            Opt::Aspect(Aspect::Square) => "Square".into(),
            Opt::Reset => "Reset".into(),
            Opt::Trash => "Delete mark".into(),
            Opt::Shows => (if v.shows == Some(Shows::Part) { "Shows: a part" } else { "Shows: whole clip" }).into(),
            Opt::Find if v.find == FindOpt::Reading => "Reading text".into(),
            Opt::Find => "Find private info".into(),
        }
    }
}

/// The options for `v`: inline swatches when `full`, else a colour
/// button; `cycler` folds the three widths into one button.
pub fn items(v: &Values, aspect: Aspect, full: bool, cycler: bool) -> Vec<OptItem> {
    let mut out = Vec::new();
    match v.kind {
        Tool::Crop => {
            for a in [Aspect::Free, Aspect::Original, Aspect::Square] {
                out.push(OptItem::new(Opt::Aspect(a), a == aspect));
            }
            out.push(OptItem::new(Opt::Reset, false));
            return out;
        }
        Tool::Redact => {
            for mode in [RedactMode::Pixelate, RedactMode::Blur] {
                out.push(OptItem::new(Opt::Mode(mode), v.mode == mode));
            }
            out.extend((0..3).map(|i| OptItem::new(Opt::Strength(i), v.strength == i)));
            if v.find != FindOpt::Off {
                out.push(OptItem::new(Opt::Find, false));
            }
        }
        kind => {
            if full {
                out.extend((0..INKS.len()).map(|i| OptItem::new(Opt::Swatch(i), v.color == i)));
            } else {
                out.push(OptItem::new(Opt::Colour, false));
            }
            if kind == Tool::Text {
                out.extend((0..3).map(|i| OptItem::new(Opt::Size(i), v.size == i)));
            } else if cycler {
                out.push(OptItem::new(Opt::WidthCycle, false));
            } else {
                out.extend((0..3).map(|i| OptItem::new(Opt::Width(i), v.width == i)));
            }
            if kind == Tool::Box {
                out.push(OptItem::new(Opt::Filled, false));
            }
            if kind == Tool::Text {
                out.push(OptItem::new(Opt::Label, false));
            }
        }
    }
    if v.selection && v.shows.is_some() {
        out.push(OptItem::new(Opt::Shows, false));
    }
    if v.selection {
        out.push(OptItem::new(Opt::Trash, false));
    }
    out
}

/// Find's cell in a row: its word is short, so it takes less than the
/// other labelled options.
pub const FIND_OPTION: f32 = 56.0;
/// "Find" at the label's size, as DejaVu Sans sets it (the widest
/// fallback), rounded up.
pub const FIND_LABEL_W: f32 = 27.0;

/// What one option costs of a group's slots.
fn slot_cost(item: &OptItem, row: bool) -> f32 {
    match item.opt {
        Opt::Find if row => FIND_OPTION / 48.0,
        _ if item.wide && row => 1.4,
        _ => 1.0,
    }
}

/// The options at a group's far end: the trash, or Find. They leave last;
/// More and Style keep them then.
pub fn at_end(opt: Opt) -> bool {
    matches!(opt, Opt::Trash | Opt::Find)
}

/// What fits a group of `cap` slots, a wide option costing 1.4 in a row:
/// inline swatches, then a colour button, then one width button. The
/// far-end option leaves last; the bool says it left.
pub fn fit(v: &Values, aspect: Aspect, full: bool, cap: usize, row: bool) -> (Vec<OptItem>, bool) {
    let cost = |list: &[OptItem]| list.iter().map(|item| slot_cost(item, row)).sum::<f32>();
    let cap = cap as f32;
    let mut list = items(v, aspect, full, false);
    if cost(&list) > cap && full {
        list = items(v, aspect, false, false);
    }
    // Beside Shows the trash leaves first, to a row of the Shows popover;
    // then the three widths become one button.
    let shows = list.iter().any(|item| item.opt == Opt::Shows);
    let mut trash_hidden = false;
    if shows && cost(&list) > cap {
        list.retain(|item| item.opt != Opt::Trash);
        trash_hidden = true;
    }
    if cost(&list) > cap {
        list = items(v, aspect, false, true);
        if trash_hidden {
            list.retain(|item| item.opt != Opt::Trash);
        }
    }
    // The far-end option (the trash, or Find) leaves last.
    if cost(&list) > cap && list.iter().any(|item| at_end(item.opt)) {
        list.retain(|item| !at_end(item.opt));
        trash_hidden = true;
    }
    (list, trash_hidden)
}

/// A swatch: the ink in a 24 u circle; chosen, a ring 3 u out.
pub fn swatch(look: &Look, index: usize, on: bool, diameter: f32) -> Div {
    let rgb = ink(index);
    let mut dot = div().size(px(diameter)).rounded_full().bg(solid(rgb));
    if rgb == 0x000000 {
        dot = dot.border_1().border_color(color(look.palette.foreground, 0.35));
    }
    let ring = div().size(px(diameter + 10.0)).rounded_full().flex().items_center().justify_center();
    if on { ring.border_2().border_color(solid(look.palette.foreground)).child(dot) } else { ring.child(dot) }
}

/// Three dots, 4, 8 and 14 u: a width, relative.
pub fn width_dot(step: usize, ink: u32) -> Div {
    let d = [4.0, 8.0, 14.0][step.min(2)];
    div().size(px(d)).rounded_full().bg(solid(ink))
}

/// What an option shows: its icon, dot or swatch, and under the icon its
/// name when `named`: where its face holds the name.
pub fn content(look: &Look, item: &OptItem, v: &Values, named: bool) -> AnyElement {
    let ink = if item.on { look.palette.foreground } else { look.palette.secondary };
    let ic = |g: Glyph, size: f32| glyph(g, size, solid(ink)).into_any_element();
    let labelled = |g: Glyph, word: &'static str| {
        if !named {
            return ic(g, 24.0);
        }
        div().flex().flex_col().items_center().gap(px(LABEL_GAP)).child(ic(g, NAMED_ICON)).child(label(word)).into_any_element()
    };
    match item.opt {
        Opt::Swatch(i) => swatch(look, i, item.on, 24.0).into_any_element(),
        Opt::Colour => swatch(look, v.color, false, 24.0).into_any_element(),
        Opt::Width(i) | Opt::Strength(i) => width_dot(i, ink).into_any_element(),
        Opt::WidthCycle => width_dot(v.width, ink).into_any_element(),
        Opt::Size(i) => div()
            .text_size(px([12.0, 16.0, 22.0][i]))
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(px(24.))
            .child("A")
            .into_any_element(),
        Opt::Filled => ic(if v.filled { Glyph::BoxFilled } else { Glyph::Box }, 24.0),
        Opt::Label => ic(if v.label { Glyph::Label } else { Glyph::Plain }, 24.0),
        Opt::Mode(RedactMode::Pixelate) => labelled(Glyph::Redact, "Pixelate"),
        Opt::Mode(RedactMode::Blur) => labelled(Glyph::Blur, "Blur"),
        Opt::Aspect(Aspect::Free) => labelled(Glyph::Free, "Free"),
        // Original is the picture's own shape; Square a square; Reset is
        // not Undo, which sits in the chrome with its own arrow.
        Opt::Aspect(Aspect::Original) => labelled(Glyph::Original, "Original"),
        Opt::Aspect(Aspect::Square) => labelled(Glyph::Square, "Square"),
        Opt::Reset => labelled(Glyph::Shared(Icon::Retry), "Reset"),
        Opt::Trash => ic(Glyph::Shared(Icon::Delete), 24.0),
        Opt::Shows => labelled(if v.shows == Some(Shows::Part) { Glyph::ShowsPart } else { Glyph::ShowsWhole }, "Shows"),
        Opt::Find => labelled(Glyph::FindText, "Find"),
    }
}

/// The pressed-fill pill of a chosen option or tool.
pub fn pill_fill(look: &Look) -> gpui::Hsla {
    color(look.palette.foreground, PRESSED_FILL)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(kind: Tool, selection: bool) -> Values {
        Values { kind, color: 0, width: 1, size: 1, filled: false, label: true, mode: RedactMode::Pixelate, strength: 1, selection, shows: None, find: FindOpt::Off }
    }

    #[test]
    fn find_sits_at_the_end_of_redact_and_leaves_last() {
        let v = Values { find: FindOpt::Ready, ..values(Tool::Redact, false) };
        let all = items(&v, Aspect::Free, true, false);
        assert_eq!(all.last().unwrap().opt, Opt::Find);
        // Pixelate 1.4 + Blur 1.4 + 3 dots + Find 56/48 = 6.97 slots: fits 7.
        let (list, hidden) = fit(&v, Aspect::Free, true, 7, true);
        assert!(!hidden && list.last().unwrap().opt == Opt::Find);
        let (list, hidden) = fit(&v, Aspect::Free, true, 6, true);
        assert!(hidden && !list.iter().any(|i| i.opt == Opt::Find));
        // A selected redaction shows its trash instead.
        let sel = items(&values(Tool::Redact, true), Aspect::Free, true, false);
        assert!(!sel.iter().any(|i| i.opt == Opt::Find));
    }

    #[test]
    fn a_narrow_group_takes_the_colour_button_then_one_width() {
        let pen = values(Tool::Pen, false);
        let (full, _) = fit(&pen, Aspect::Free, true, 10, true);
        assert_eq!(full.len(), 9);
        let (short, _) = fit(&pen, Aspect::Free, true, 7, true);
        assert_eq!(short.iter().map(|i| i.opt).collect::<Vec<_>>(), [Opt::Colour, Opt::Width(0), Opt::Width(1), Opt::Width(2)]);
        let (tiny, _) = fit(&pen, Aspect::Free, false, 2, true);
        assert_eq!(tiny.iter().map(|i| i.opt).collect::<Vec<_>>(), [Opt::Colour, Opt::WidthCycle]);
    }

    #[test]
    fn the_trash_leaves_last_and_says_so() {
        let arrow = values(Tool::Arrow, true);
        let (list, hidden) = fit(&arrow, Aspect::Free, false, 5, true);
        assert!(!hidden && list.last().unwrap().opt == Opt::Trash);
        let (list, hidden) = fit(&arrow, Aspect::Free, false, 2, true);
        assert!(hidden && !list.iter().any(|i| i.opt == Opt::Trash));
    }

    #[test]
    fn beside_shows_the_trash_leaves_first_then_the_widths_fold() {
        let arrow = Values { shows: Some(Shows::Whole), ..values(Tool::Arrow, true) };
        let opts = |cap: usize| {
            let (list, hidden) = fit(&arrow, Aspect::Free, true, cap, true);
            (list.iter().map(|i| i.opt).collect::<Vec<_>>(), hidden)
        };
        // Colour, three widths, Shows (1.4 cells) and the trash: 6.4 cells.
        assert_eq!(opts(10), (vec![Opt::Colour, Opt::Width(0), Opt::Width(1), Opt::Width(2), Opt::Shows, Opt::Trash], false));
        assert_eq!(opts(6), (vec![Opt::Colour, Opt::Width(0), Opt::Width(1), Opt::Width(2), Opt::Shows], true));
        assert_eq!(opts(5), (vec![Opt::Colour, Opt::WidthCycle, Opt::Shows], true));
        // A mark of a screenshot has no Shows.
        assert!(!fit(&values(Tool::Arrow, true), Aspect::Free, true, 10, true).0.iter().any(|i| i.opt == Opt::Shows));
    }

    #[test]
    fn redact_and_crop_have_their_own_options() {
        let redact = items(&values(Tool::Redact, false), Aspect::Free, true, false);
        assert_eq!(redact.len(), 5);
        assert!(redact[0].on && redact[0].wide);
        let crop = items(&values(Tool::Crop, true), Aspect::Square, true, false);
        assert_eq!(crop.len(), 4);
        assert!(crop[2].on);
    }
}

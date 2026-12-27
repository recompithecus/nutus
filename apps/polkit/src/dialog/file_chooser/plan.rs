//! The picker's layout, decided once per size: a pure function of the
//! surface's width and height, the input, and what the request needs. The
//! mock-up's `plan.js` is the same function; its thresholds are guesses
//! until measured on asama and the desk.
//!
//! Lengths are in the app's own units, as the theme's are. The thresholds
//! below are the design's shell logical pixels, touch then pointer.

use denial_look::theme::{Input, Metric, Theme};

/// Below this width the side list cannot stand beside a page.
const LIST_MIN: Metric = Metric::shell(340.0, 232.0);
const LIST_MAX: Metric = Metric::shell(420.0, 280.0);
const LIST_SHARE: Metric = Metric::new(0.30, 0.26);
const PAGE_MIN: Metric = Metric::shell(420.0, 400.0);
/// Two panes also need this much height, or the side list shows two rows.
const PANES_MIN_HEIGHT: Metric = Metric::shell(420.0, 300.0);
/// Under this height the head becomes one strip with the crumbs.
const TALL_MIN: Metric = Metric::shell(560.0, 360.0);
/// Rows grow size and time columns at this content width.
const COLUMNS_MIN: Metric = Metric::shell(720.0, 520.0);
/// The least width of a picture tile.
const TILE_MIN: Metric = Metric::shell(132.0, 120.0);
/// The action row joins a strip head from this width.
const FOOT_INLINE_MIN: Metric = Metric::shell(1100.0, 900.0);
/// The app's choices may take this share of the height before they fold
/// into Options.
pub const CHOICES_SHARE: Metric = Metric::same(0.4);

/// Whether `have` meets `need`, to a thousandth of a unit: sizes come
/// through float conversions, and a thousandth of a unit is not a pixel.
fn fits(have: f32, need: f32) -> bool {
    thousandths(have) >= thousandths(need)
}

fn thousandths(length: f32) -> f32 {
    (length * 1000.0).round()
}

/// How many cells of at least `least` fit in `width`.
fn tiles_in(width: f32, least: f32) -> usize {
    let floor = (width / least).floor() as usize;
    if fits(width, (floor + 1) as f32 * least) {
        floor + 1
    } else {
        floor
    }
}

/// What the request needs room for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Need {
    /// Rows the filter and the app's choices take.
    pub choice_rows: usize,
    /// A name field is shown (Save).
    pub save: bool,
    /// An action row is shown at all.
    pub act: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    /// A bar over the crumbs: the close glyph, the title and the app.
    Bar,
    /// One strip holds the head, the crumbs and the tools.
    Strip,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub input: Input,
    /// From the content to the surface's sides.
    pub edge: f32,
    /// Places stand beside the folder.
    pub two_panes: bool,
    pub side: f32,
    pub main: f32,
    /// The folder's content width, inside its edges.
    pub content: f32,
    pub head: Head,
    pub foot_inline: bool,
    pub choices_fold: bool,
    /// Rows show size and time as columns.
    pub columns: bool,
    pub tile_columns: usize,
    pub tile: f32,
}

/// The height a row of choices takes: the theme's row, at least a
/// target; a theme whose rows take their content's height gives no floor.
pub fn row_height(theme: &Theme, input: Input) -> f32 {
    theme
        .space
        .row_floor
        .at(input)
        .max(theme.sizes.target.at(input))
}

/// How the picker lays itself out in a `width` × `height` surface.
pub fn plan(width: f32, height: f32, input: Input, need: Need, theme: &Theme) -> Plan {
    let at = |metric: Metric| metric.at(input);
    // Thresholds given for Denial's own look, in this theme.
    let spec = |metric: Metric| theme.spec(metric).at(input);
    let space = &theme.space;
    let edge = if width < at(space.narrow) {
        at(space.edge_tight)
    } else {
        at(space.edge)
    };
    let two_panes =
        fits(width, spec(LIST_MIN) + spec(PAGE_MIN)) && fits(height, spec(PANES_MIN_HEIGHT));
    let side = if two_panes {
        (width * at(LIST_SHARE))
            .round()
            .clamp(spec(LIST_MIN), spec(LIST_MAX))
    } else {
        0.0
    };
    let main = width - side;
    let content = (main - 2.0 * edge).max(0.0);
    let head = if fits(height, spec(TALL_MIN)) {
        Head::Bar
    } else {
        Head::Strip
    };
    let foot_inline = head == Head::Strip && fits(width, spec(FOOT_INLINE_MIN)) && need.act;
    let choices = need.choice_rows as f32 * row_height(theme, input);
    let choices_fold = choices > 0.0 && !fits(at(CHOICES_SHARE) * height, choices);
    let tile_columns = tiles_in(content, spec(TILE_MIN)).max(2);
    Plan {
        input,
        edge,
        two_panes,
        side,
        main,
        content,
        head,
        foot_inline,
        choices_fold,
        columns: fits(content, spec(COLUMNS_MIN)),
        tile_columns,
        tile: content / tile_columns as f32,
    }
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;

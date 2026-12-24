//! A theme: every value an app's look is built from, in one place. The
//! colours of each appearance, the type scale, the spacing roles, the sizes
//! of controls, the radius base, how states are drawn, elevation, timing,
//! the accent's rule and the fonts. [`DENIAL`] is Denial's own look and the
//! default; the user picks another by its id in `appearance.theme`. The
//! others are files the user installs ([`crate::theme_file`]) and the
//! build's own ([`crate::contributed`]).
//!
//! Lengths are in an app's own units ([`crate::APP_ZOOM`]). A length that a
//! finger needs larger than a pointer is a [`Metric`]; an app says which
//! input it is laid out for with [`Input`].

use crate::palette::{self, Palette};
use crate::spring::SpringParams;
use crate::{APP_ZOOM, floating, mobile, motion};

/// What a window is laid out for: a finger or a pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Input {
    #[default]
    Touch,
    Pointer,
}

/// A length the spec gives in the shell's logical pixels, in an app's own
/// units, for a theme whose app text ratio ([`Theme::app_text_ratio`]) is
/// `app_text_ratio`: the one conversion from a spec's lengths. Denial
/// draws every window at the App size, so the length then shows at the
/// spec's size divided by the ratio, times the App size, as web pages do.
/// Never divide by [`APP_ZOOM`] alone; that leaves the ratio out.
pub const fn shell_length(lp: f32, app_text_ratio: f32) -> f32 {
    lp / (APP_ZOOM * app_text_ratio)
}

/// [`shell_length`] back: an app's length in the spec's shell lp.
pub const fn as_shell_length(units: f32, app_text_ratio: f32) -> f32 {
    units * APP_ZOOM * app_text_ratio
}

/// A length for each input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metric {
    pub touch: f32,
    pub pointer: f32,
}

impl Metric {
    pub const fn new(touch: f32, pointer: f32) -> Self {
        Self { touch, pointer }
    }

    /// The same length for both inputs.
    pub const fn same(length: f32) -> Self {
        Self::new(length, length)
    }

    /// A length given in the shell's logical pixels, as Denial's design
    /// documents give them, in an app's own units at Denial's own app text
    /// ratio, 1 ([`shell_length`]). A theme with another ratio gives its
    /// lengths with [`Metric::shell_at`]; code that holds a length for every
    /// theme, such as a layout's threshold, takes it through [`Theme::spec`].
    pub const fn shell(touch: f32, pointer: f32) -> Self {
        Self::shell_at(touch, pointer, 1.0)
    }

    /// [`Metric::shell`] for a theme whose app text ratio is
    /// `app_text_ratio`.
    pub const fn shell_at(touch: f32, pointer: f32, app_text_ratio: f32) -> Self {
        Self::new(
            shell_length(touch, app_text_ratio),
            shell_length(pointer, app_text_ratio),
        )
    }

    pub const fn at(self, input: Input) -> f32 {
        match input {
            Input::Touch => self.touch,
            Input::Pointer => self.pointer,
        }
    }

    /// This length times `factor`, for both inputs.
    pub const fn times(self, factor: f32) -> Self {
        Self::new(self.touch * factor, self.pointer * factor)
    }
}

/// The text sizes, largest first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeScale {
    /// One per screen at most: a tall home title.
    pub display: Metric,
    /// A screen's name in its bar.
    pub heading: Metric,
    /// Row titles, menu options, search text.
    pub title: Metric,
    /// Details, values, section names.
    pub body: Metric,
    /// The smallest text: chips, hints.
    pub caption: Metric,
}

/// Font weights, as CSS numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weights {
    /// Details, values and body text.
    pub regular: f32,
    /// Names you act on: row titles, options, screen names.
    pub medium: f32,
    /// What must stand out: a screen's title, an action.
    pub strong: f32,
}

/// The spacing roles. Each is a step of one unit in a theme that has a
/// scale ([`Steps`]); Denial's own look gives each its value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// Between floating groups and islands, and from them to the window's
    /// edge.
    pub gutter: Metric,
    /// From a page's content to the window's sides.
    pub edge: Metric,
    /// `edge` in a window narrower than `narrow`: space yields first.
    pub edge_tight: Metric,
    pub narrow: Metric,
    /// Between two groups of rows.
    pub group_gap: Metric,
    /// From a row's content to its group's sides.
    pub inset: Metric,
    /// From a row's content to its top and bottom.
    pub inset_y: Metric,
    /// Above a section's name, from the group before it.
    pub label_above: Metric,
    /// Between a section's name and its group.
    pub label_below: Metric,
    /// Under a screen's bar, or under the search field.
    pub page_top: Metric,
    /// Between a glyph or a value and the words beside it.
    pub gap_glyph: Metric,
    /// Between a title and the line under it.
    pub gap_line: Metric,
    /// Between a row's words and the control under them.
    pub gap_control: Metric,
    /// Top and bottom of a floating panel.
    pub panel_pad: Metric,
    /// How far a highlight (pressed, selected, hovered) is drawn in from
    /// its row on every side; 0 fills the row.
    pub highlight: Metric,
    /// The least height of a row: 0 lets the content decide alone.
    pub row_floor: Metric,
}

/// Seven steps of one spacing unit, for a theme to build its roles from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steps {
    pub xxs: Metric,
    pub xs: Metric,
    pub s: Metric,
    pub sm: Metric,
    pub m: Metric,
    pub l: Metric,
    pub xl: Metric,
}

impl Steps {
    /// The steps of `unit`: u/8, u/4, u/2, 3u/4, u, 3u/2, 2u.
    pub const fn of(unit: Metric) -> Self {
        Self {
            xxs: unit.times(0.125),
            xs: unit.times(0.25),
            s: unit.times(0.5),
            sm: unit.times(0.75),
            m: unit,
            l: unit.times(1.5),
            xl: unit.times(2.0),
        }
    }
}

/// Sizes of the controls the apps share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// The smallest thing a finger or a pointer can hit.
    pub target: Metric,
    /// A glyph beside a row's words.
    pub glyph: Metric,
    /// The square a row's glyph sits on; 0 draws the glyph bare.
    pub plate: Metric,
    /// A chevron at the end of a row that opens another screen.
    pub chevron: Metric,
    /// A switch: its track and its knob.
    pub switch_width: Metric,
    pub switch_height: Metric,
    pub knob: Metric,
    /// A slider: its rail, its thumb and how tall a band takes the touch.
    pub rail: Metric,
    pub thumb: Metric,
    pub slider_hit: Metric,
    /// A segmented choice's options.
    pub segment: Metric,
    /// A search or text field.
    pub field: Metric,
    /// A screen's bar: back and its name.
    pub bar: Metric,
    /// A colour's dot, as beside an accent's name.
    pub dot: Metric,
    /// An option in a menu or a list of choices.
    pub option: Metric,
}

/// A palette role drawn opaque.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Canvas,
    Raised,
    Control,
}

impl Tier {
    /// This role's colour in `palette`.
    pub fn of(self, palette: &Palette) -> u32 {
        match self {
            Tier::Canvas => palette.canvas,
            Tier::Raised => palette.raised,
            Tier::Control => palette.control,
        }
    }
}

/// What a mark over a picture stands on: a picked file's check, a
/// video's play glyph. A picture is no surface whose tone the theme sets,
/// so the mark takes a disc of its own under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureMark {
    /// The disc's width.
    pub disc: Metric,
    pub ground: MarkGround,
}

/// The disc's colour, and so the mark's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MarkGround {
    /// A role of the appearance's palette, opaque; the mark in its
    /// foreground.
    Tier(Tier),
    /// A role of the theme's dark palette at `alpha`, in both
    /// appearances; the mark in the dark palette's foreground, so it
    /// reads on a white picture and on a black one.
    Dark { tier: Tier, alpha: f32 },
}

/// How a state fills what it marks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    /// Nothing: what is under it shows.
    Clear,
    /// The foreground at this alpha, over whatever is under it.
    Ink(f32),
    /// The secondary text colour, opaque.
    Secondary,
    /// A palette role, opaque.
    Tier(Tier),
    /// The user's accent.
    Accent,
}

impl Fill {
    /// The colour and alpha of this fill in `palette`, with `accent`.
    pub fn resolve(self, palette: &Palette, accent: u32) -> (u32, f32) {
        match self {
            Fill::Clear => (palette.foreground, 0.0),
            Fill::Ink(alpha) => (palette.foreground, alpha),
            Fill::Secondary => (palette.secondary, 1.0),
            Fill::Tier(tier) => (tier.of(palette), 1.0),
            Fill::Accent => (accent, 1.0),
        }
    }
}

/// How each state is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct States {
    /// A control at rest inside a group: a field, a switch's track.
    pub control: Fill,
    /// Something under the finger.
    pub pressed: Fill,
    /// Something under the pointer.
    pub hover: Fill,
    /// The shown page in a list.
    pub selected: Fill,
    /// The picked option of a segmented choice, and what it sits in.
    pub picked: Fill,
    pub segment_track: Fill,
    /// How much: a slider's fill up to its level.
    pub quantity: Fill,
    /// A pressed option in a floating panel, where no tier is above.
    pub veil: Fill,
    /// The opacity of something that cannot be used.
    pub disabled: f32,
}

/// A shadow: black at `alpha`, `offset` down, blurred by `blur`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub offset: Metric,
    pub blur: Metric,
    pub alpha: f32,
}

/// What lifts things off what is under them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Elevation {
    /// Whether an island on its own takes the palette's shadow and edge;
    /// without them groups are told apart by their fill alone.
    pub island_shadow: bool,
    /// What floats over content: a menu, a dialog.
    pub floating: Shadow,
    /// The width of a hairline: a floating panel's edge, a divider.
    pub hairline: f32,
    /// Whether rows of one kind in one group have a hairline between them;
    /// without it, space and the press fill show a row's extent.
    pub row_dividers: bool,
}

/// The radius base and how corners nest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    /// The radius at roundness 1, for windows and the interface alike.
    pub base: f32,
    /// A group sits this far in from what holds it, which its corner
    /// follows; at least `group_share` of the interface radius.
    pub group_inset: f32,
    pub group_share: f32,
    /// What is nested in a container keeps this share of its corner.
    pub nested_share: f32,
    pub min: f32,
    /// A group laid out for the pointer takes this share of a touch one's.
    pub pointer_share: f32,
}

impl Radii {
    /// The corner of a shape set `inset` into a container with the corner
    /// `container`: it follows the container's, and keeps a share of it where
    /// the inset would take it all.
    pub fn nested(&self, container: f32, inset: f32) -> f32 {
        (container - inset)
            .max(container * self.nested_share)
            .max(self.min)
    }
}

/// How long things take, in milliseconds on Denial's duration scale, and
/// the distances that go with them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    /// A window's launch: its parts rise and fade in one after another.
    pub launch_delay: u64,
    pub launch_step: u64,
    pub launch: u64,
    pub launch_rise: f32,
    /// Between screens: what leaves fades out, then what arrives rises in.
    pub out: u64,
    pub arrive: u64,
    pub arrive_step: u64,
    pub arrive_rise: f32,
    /// A screen pushed over another slides in.
    pub slide: u64,
    /// What dims under a dialog or a menu, and how far.
    pub dim: u64,
    pub dim_alpha: f32,
    /// Something small that fades in, as what a row opens.
    pub fade: u64,
    /// A press stays shown at least this long.
    pub press_hold: u64,
    /// Pointer transients and scrims.
    pub quick: u64,
    /// What closes or returns.
    pub settle: u64,
    /// The spring a control moves on: a switch's knob, a choice's slab.
    pub control: SpringParams,
}

/// How the accent's companions are found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AccentRule {
    /// Text on the accent is the foreground that reads best on it; accent
    /// text moves toward the foreground until it reads on the canvas.
    Readable,
    /// The accent keeps `ratio` against the control tier, the lightest
    /// surface it sits on, moved in tone until it does; text on it is a
    /// deep tone of its own hue (white in the light appearance), also at
    /// `ratio`; accent text is the accent.
    Floor { ratio: f32 },
}

/// Which of a palette's text colours a part takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    /// The accent, moved until it reads as text.
    Accent,
    Foreground,
    Secondary,
    Tertiary,
}

/// Where a section's name stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelPlace {
    /// In its group, over the first row.
    Inside,
    /// Over its group, nearer to it than to the group before.
    Above,
}

/// How a section's name is written, whatever the app's own words are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    Upper,
    Sentence,
}

/// A section's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label {
    pub place: LabelPlace,
    pub case: Case,
    pub ink: Ink,
}

/// What a glyph that leads a row or a card stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyphs {
    /// A disc or a tile in the control fill.
    Plate,
    /// Nothing.
    Bare,
}

/// The kinds of the shapes a theme chooses from, named as the shell names
/// them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Components {
    pub glyphs: Glyphs,
}

/// How the parts the apps share are drawn (`denial_look_gpui::parts`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    /// Rows, names and text take the theme's roles: `space`, `type_scale` and
    /// `weights`. Without it each app keeps the measures it was drawn with,
    /// as in Denial's own look.
    pub roles: bool,
    pub label: Label,
    /// The shown place in navigation: a tab, a page in a side list.
    pub place: Fill,
    /// The button that starts what a screen is for.
    pub action: Fill,
    /// The button beside it that leaves things as they are, Cancel; without a
    /// fill its text is the secondary colour.
    pub secondary: Fill,
    /// An option that is on where several can be, or none: a weekday. One
    /// that is off has the control fill. Where both have the same, the text of
    /// the one that is on takes the accent.
    pub toggled: Fill,
    /// As `toggled`, for one that is a circle: a weekday's letter, a call's
    /// Mute.
    pub round_toggled: Fill,
    /// The dot on something not read yet.
    pub unread: Fill,
    /// Your side of a conversation.
    pub own: Fill,
    /// Words and glyphs that stand out from the text around them: what a
    /// search matched, a link.
    pub mark: Ink,
}

/// Whether the desktop shows through what the shell and the apps are drawn
/// on. A theme's file says so for both ([`crate::Look::surfaces`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surfaces {
    /// Never, whatever the user's transparency setting is.
    Opaque,
    /// As glass, at the user's opacities, also when they turned it off.
    Glass,
}

/// Every value an app's look is built from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Its name in `appearance.theme`.
    pub id: &'static str,
    pub dark: Palette,
    pub light: Palette,
    pub states: States,
    pub type_scale: TypeScale,
    pub weights: Weights,
    pub space: Space,
    pub sizes: Sizes,
    pub radii: Radii,
    pub elevation: Elevation,
    pub parts: Parts,
    pub components: Components,
    pub timing: Timing,
    pub accent: AccentRule,
    /// The accent colours Settings offers besides the wallpaper's and a
    /// custom one: each its name and ARGB, as Denial keeps it.
    pub accents: &'static [(&'static str, u32)],
    /// Font families in the order they are tried after the user's own.
    pub fonts: &'static [&'static str],
    /// The disc under a mark over a picture.
    pub picture_mark: PictureMark,
    /// How many of the shell's logical pixels in the theme's spec make one
    /// CSS pixel of a web page's text at the same App size: an app title of
    /// `title` spec lp is as large as a web title of `title / ratio` px.
    /// Its lengths go through [`shell_length`] with it. Denial's own is 1.
    pub app_text_ratio: f32,
}

impl Theme {
    /// `spec`, a length given for Denial's own ratio ([`Metric::shell`]),
    /// in this theme: a layout's threshold grows and shrinks with the
    /// theme's lengths.
    pub fn spec(&self, spec: Metric) -> Metric {
        spec.times(1.0 / self.app_text_ratio)
    }
}

/// Denial's own look: the values its apps have always had.
pub const DENIAL: Theme = Theme {
    id: "denial",
    dark: palette::DARK,
    light: palette::LIGHT,
    states: States {
        control: Fill::Ink(crate::CONTROL_FILL),
        pressed: Fill::Ink(crate::PRESSED_FILL),
        hover: Fill::Ink(crate::HOVER_FILL),
        selected: Fill::Ink(crate::CONTROL_FILL),
        picked: Fill::Accent,
        segment_track: Fill::Ink(crate::CONTROL_FILL),
        quantity: Fill::Accent,
        veil: Fill::Ink(crate::PRESSED_FILL),
        disabled: 0.5,
    },
    type_scale: TypeScale {
        display: Metric::same(28.0),
        heading: Metric::same(20.0),
        title: Metric::same(16.0),
        body: Metric::same(14.0),
        caption: Metric::same(12.0),
    },
    weights: Weights {
        regular: 400.0,
        medium: 400.0,
        strong: 600.0,
    },
    space: Space {
        gutter: Metric::same(crate::INSET),
        edge: Metric::same(mobile::CONTENT_EDGE),
        edge_tight: Metric::same(mobile::CONTENT_EDGE),
        narrow: Metric::same(0.0),
        group_gap: Metric::same(mobile::ISLAND_GAP),
        inset: Metric::new(16.0, 12.0),
        inset_y: Metric::same(12.0),
        label_above: Metric::same(10.0),
        label_below: Metric::same(6.0),
        page_top: Metric::same(10.0),
        gap_glyph: Metric::same(14.0),
        gap_line: Metric::same(2.0),
        gap_control: Metric::same(4.0),
        panel_pad: Metric::same(6.0),
        highlight: Metric::same(0.0),
        row_floor: Metric::same(0.0),
    },
    sizes: Sizes {
        target: Metric::same(mobile::TOUCH),
        glyph: Metric::same(22.0),
        plate: Metric::new(40.0, 33.0),
        chevron: Metric::same(20.0),
        switch_width: Metric::same(45.0),
        switch_height: Metric::same(26.0),
        knob: Metric::same(20.0),
        rail: Metric::same(26.0),
        thumb: Metric::same(3.0),
        slider_hit: Metric::same(48.0),
        segment: Metric::same(36.0),
        field: Metric::new(48.0, 40.0),
        bar: Metric::same(mobile::GROUP_HEIGHT),
        dot: Metric::same(16.0),
        option: Metric::same(mobile::TOUCH),
    },
    radii: Radii {
        base: crate::BASE_RADIUS,
        group_inset: crate::INSET,
        group_share: crate::GROUP_SHARE,
        nested_share: crate::NESTED_SHARE,
        min: crate::MIN_RADIUS,
        pointer_share: 1.0,
    },
    elevation: Elevation {
        island_shadow: true,
        floating: Shadow {
            offset: Metric::same(floating::SHADOW_OFFSET_Y),
            blur: Metric::same(floating::SHADOW_BLUR),
            alpha: palette::DARK.shadow_alpha,
        },
        hairline: floating::EDGE_WIDTH,
        row_dividers: true,
    },
    parts: Parts {
        roles: false,
        label: Label {
            place: LabelPlace::Inside,
            case: Case::Upper,
            ink: Ink::Accent,
        },
        place: Fill::Accent,
        action: Fill::Accent,
        secondary: Fill::Ink(crate::CONTROL_FILL),
        toggled: Fill::Accent,
        round_toggled: Fill::Accent,
        unread: Fill::Accent,
        own: Fill::Accent,
        mark: Ink::Accent,
    },
    components: Components {
        glyphs: Glyphs::Plate,
    },
    timing: Timing {
        launch_delay: motion::LAUNCH_DELAY,
        launch_step: motion::LAUNCH_STEP,
        launch: motion::LAUNCH,
        launch_rise: motion::LAUNCH_RISE,
        out: motion::OUT,
        arrive: motion::IN,
        arrive_step: motion::IN_STEP,
        arrive_rise: motion::IN_RISE,
        slide: motion::SLIDE,
        dim: motion::DIM,
        dim_alpha: motion::DIM_ALPHA,
        fade: motion::CHIP_FADE,
        press_hold: 0,
        quick: 160,
        settle: 200,
        control: SpringParams::new(900.0, 60.0),
    },
    accent: AccentRule::Readable,
    accents: &DENIAL_ACCENTS,
    fonts: &crate::look::FALLBACK_FONTS,
    // The ground, as wide as a switch is high.
    picture_mark: PictureMark {
        disc: Metric::same(26.0),
        ground: MarkGround::Tier(Tier::Canvas),
    },
    app_text_ratio: 1.0,
};

/// The accent colours Settings has always offered.
const DENIAL_ACCENTS: [(&str, u32); 6] = [
    ("Lavender", 0xFFD0BCFF),
    ("Blue", 0xFF8AB4F8),
    ("Teal", 0xFF5EC4C0),
    ("Green", 0xFF8FD9A8),
    ("Amber", 0xFFF2B35E),
    ("Rose", 0xFFF28AA8),
];

/// Every theme an app knows: Denial's own first, the default, then the
/// installed ones ([`crate::theme_file`]), then the build's contributed ones
/// no file replaces. It reads the theme folders: never call it from a render.
pub fn themes() -> impl Iterator<Item = &'static Theme> {
    let installed = crate::installed::all().into_iter();
    let installed: Vec<_> = installed.filter_map(|(_, found)| found.theme).collect();
    let contributed: Vec<_> = contributed()
        .filter(|theme| installed.iter().all(|file| file.id != theme.id))
        .collect();
    std::iter::once(&DENIAL).chain(installed).chain(contributed)
}

pub(crate) fn contributed() -> impl Iterator<Item = &'static Theme> {
    crate::contributed::THEMES.iter().copied()
}

/// The theme named `id`; `None` for an id no theme has. Denial's own always
/// wins; a file replaces a contributed theme with its id. It reads the
/// theme's file: never call it from a render.
pub fn by_id(id: &str) -> Option<&'static Theme> {
    if id == DENIAL.id {
        return Some(&DENIAL);
    }
    crate::installed::by_id(id)
        .and_then(|found| found.theme)
        .or_else(|| contributed().find(|theme| theme.id == id))
}

impl Theme {
    /// [`crate::Look::text_size`], for what keeps no look.
    pub fn text_size(&self, own: f32) -> f32 {
        if !self.parts.roles || own > 22.0 {
            return own;
        }
        let scale = &self.type_scale;
        let role = match own {
            18.0.. => scale.heading,
            15.0.. => scale.title,
            12.0.. => scale.body,
            _ => scale.caption,
        };
        role.at(crate::live::session_input())
    }
}

impl Theme {
    /// Whether what is drawn with either is as large: they differ at most in
    /// colours, corners and motion, so a list's rows keep their heights.
    pub fn measures_as(&self, other: &Theme) -> bool {
        std::ptr::eq(self, other)
            || (self.type_scale == other.type_scale
                && self.weights == other.weights
                && self.space == other.space
                && self.sizes == other.sizes
                && self.parts == other.parts
                && self.components == other.components
                && self.app_text_ratio == other.app_text_ratio
                && self.elevation.hairline == other.elevation.hairline
                && self.elevation.row_dividers == other.elevation.row_dividers)
    }
}

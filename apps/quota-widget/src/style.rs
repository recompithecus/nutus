//! The sizes and colours the widget draws with, from denial-look's theme.
//!
//! A widget's surface is laid out in the shell's logical pixels, not in an
//! app's own units, so the theme's lengths go back through
//! [`as_shell_length`]. Only the text sizes are the theme's; the rest is a share of
//! the body size, so the agreed picture keeps its proportions in every theme and
//! nothing comes under the tile's round corners.

use denial_look::theme::{Input, Metric, as_shell_length};
use denial_look::{Appearance, Look, lerp_rgb};

use crate::board::{Tint, Tone};

/// Denial's shell has a warning colour (`performanceWarning`) and
/// denial-look none yet: the same amber, for each appearance.
const WARNING_DARK: u32 = 0xFFCC66;
const WARNING_LIGHT: u32 = 0x7A5900;
/// How far the hottest surplus goes from the warning colour to the error one.
const HEAT_SHARE: f32 = 0.55;

/// Lengths in the shell's logical pixels.
#[derive(Clone, Copy, Debug)]
pub struct Sizes {
    /// From the tile's edge to its content.
    pub inset: f32,
    /// Between the parts of a row.
    pub gap: f32,
    /// Between a mark and its row, and a row and its refills.
    pub wide_gap: f32,
    pub body: f32,
    pub caption: f32,
    /// The one number of a service on a small tile.
    pub number: f32,
    pub mark: f32,
    pub small_mark: f32,
    /// A lane's height, and a Gemini dot's width.
    pub lane: f32,
    /// The gap in a lane at an even spend.
    pub cut: f32,
    /// The line of a dot that is a ring.
    pub ring: f32,
    /// Between two lanes of one service.
    pub row_gap: f32,
    /// The columns of a row: the window's name, its number, its time, and
    /// the service's refills.
    pub label: f32,
    pub value: f32,
    pub clock: f32,
    pub refills: f32,
}

impl Sizes {
    fn of(look: &Look) -> Self {
        let theme = look.theme;
        let shell = |metric: Metric| as_shell_length(metric.at(Input::Touch), theme.app_text_ratio);
        let body = shell(theme.type_scale.body);
        let caption = shell(theme.type_scale.caption);
        Self {
            inset: body * 1.375,
            gap: body * 0.6875,
            wide_gap: body,
            body,
            caption,
            number: body * 1.375,
            mark: body * 1.5,
            small_mark: body * 1.25,
            lane: body * 0.75,
            cut: body * 0.25,
            ring: body * 0.125,
            row_gap: caption,
            label: body * 2.75,
            value: body * 1.875,
            clock: body * 1.625,
            refills: body * 3.875,
        }
    }

    /// Every length times `k`, for a tile too short for the full size.
    pub fn scaled(self, k: f32) -> Self {
        Self {
            inset: self.inset * k,
            gap: self.gap * k,
            wide_gap: self.wide_gap * k,
            body: self.body * k,
            caption: self.caption * k,
            number: self.number * k,
            mark: self.mark * k,
            small_mark: self.small_mark * k,
            lane: self.lane * k,
            cut: self.cut * k,
            ring: self.ring * k,
            row_gap: self.row_gap * k,
            label: self.label * k,
            value: self.value * k,
            clock: self.clock * k,
            refills: self.refills * k,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Colours {
    /// The tile's ground and its alpha.
    pub ground: (u32, f32),
    pub ink: u32,
    pub quiet: u32,
    /// A lane's fill up to its level, and what is under it. Not the theme's
    /// quantity fill: the accent means a banked refill here.
    pub fill: u32,
    pub track: u32,
    refill: u32,
    warning: u32,
    bad: u32,
}

impl Colours {
    fn of(look: &Look) -> Self {
        let palette = &look.palette;
        Self {
            ground: look.backing(),
            ink: palette.foreground,
            quiet: palette.tertiary,
            fill: palette.secondary,
            track: palette.control,
            refill: look.accent_text,
            warning: match look.appearance {
                Appearance::Dark => WARNING_DARK,
                Appearance::Light => WARNING_LIGHT,
            },
            bad: palette.error,
        }
    }

    /// `tone`'s colour, with `plain` for what has no news.
    pub fn tone(&self, tone: Tone, plain: u32) -> u32 {
        match tone {
            Tone::Plain => plain,
            Tone::Warning => self.warning,
            Tone::Bad => self.bad,
        }
    }

    /// A service's mark and its refill count.
    pub fn tint(&self, tint: Tint) -> u32 {
        match tint {
            Tint::None => self.ink,
            Tint::Refill => self.refill,
            Tint::Soon => self.warning,
        }
    }

    /// The credit past an even spend.
    pub fn heat(&self, heat: f32) -> u32 {
        lerp_rgb(self.warning, self.bad, heat * HEAT_SHARE)
    }
}

pub struct Style {
    pub sizes: Sizes,
    pub colours: Colours,
    /// The weight of numbers; everything else is regular.
    pub strong: u16,
    pub regular: u16,
    /// The opacity of an old reading.
    pub dimmed: f32,
    /// Font families in the order they are tried.
    pub fonts: Vec<String>,
}

impl Style {
    pub fn of(look: &Look) -> Self {
        let theme = look.theme;
        Self {
            sizes: Sizes::of(look),
            colours: Colours::of(look),
            strong: theme.weights.medium as u16,
            regular: theme.weights.regular as u16,
            dimmed: theme.states.disabled,
            fonts: look
                .font
                .iter()
                .cloned()
                .chain(theme.fonts.iter().map(|&family| family.to_owned()))
                .collect(),
        }
    }
}

//! The colors and alphas of each appearance.

/// Every color and alpha that changes with the appearance. Apps select
/// these roles; they never copy the values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub canvas: u32,
    pub raised: u32,
    pub control: u32,
    /// Tint of the window backing, glass groups and chips.
    pub glass: u32,
    pub foreground: u32,
    pub secondary: u32,
    /// The quietest text: details, section names, placeholders, chevrons.
    pub tertiary: u32,
    /// The fill of what floats over content: a menu, a dialog.
    pub panel: u32,
    pub separator: u32,
    pub separator_alpha: f32,
    /// Error text, as in a chip that says a message was not sent.
    pub error: u32,
    /// Success, as in an island that says the data is protected.
    pub success: u32,
    /// Glass groups never go below this tint alpha.
    pub group_floor: f32,
    /// Chips never go below this tint alpha.
    pub chip_floor: f32,
    /// The window backing and an island's glass together never tint the
    /// frost less than this, so secondary text on an island keeps 4.5:1
    /// even over white frost (black frost in the light appearance).
    pub island_floor: f32,
    /// Islands lit as panes: the foreground at this alpha over a ground
    /// at least `ground_floor` deep, so islands read lighter than the
    /// gutters, as they do in the light appearance, where the glass is
    /// white. Zero keeps islands as deeper glass than the ground.
    pub pane_lift: f32,
    /// The window backing never tints the frost less than this while
    /// islands are lit panes: deep enough that a lit island still keeps
    /// secondary text at 4.5:1 over white frost.
    pub ground_floor: f32,
    /// Black at this alpha under floating groups and islands.
    pub shadow_alpha: f32,
    /// Foreground at this alpha on the edge of groups and chips.
    pub edge_alpha: f32,
    /// Foreground at this alpha on the edge of islands; zero for none.
    pub island_edge_alpha: f32,
}

pub const DARK: Palette = Palette {
    canvas: 0x22211F,
    raised: 0x2C2B29,
    control: 0x383734,
    glass: 0x000000,
    foreground: 0xF2F1EF,
    secondary: 0xBBB9B5,
    tertiary: 0xBBB9B5,
    panel: 0x2C2B29,
    separator: 0xB5B2AB,
    separator_alpha: 0x24 as f32 / 255.0,
    error: 0xFF8A80,
    success: 0x81C995,
    group_floor: 0.30,
    chip_floor: 0.50,
    island_floor: 0.72,
    pane_lift: 0.06,
    ground_floor: 0.77,
    shadow_alpha: 0.18,
    edge_alpha: 0.12,
    island_edge_alpha: 0.0,
};

pub const LIGHT: Palette = Palette {
    canvas: 0xF7F6F3,
    raised: 0xFFFFFF,
    control: 0xEEECE7,
    glass: 0xFFFFFF,
    foreground: 0x292825,
    secondary: 0x625F59,
    tertiary: 0x625F59,
    panel: 0xFFFFFF,
    separator: 0x625F59,
    separator_alpha: 0.16,
    error: 0xB3261E,
    success: 0x188038,
    group_floor: 0.50,
    chip_floor: 0.70,
    island_floor: 0.86,
    pane_lift: 0.0,
    ground_floor: 0.0,
    shadow_alpha: 0.08,
    edge_alpha: 0.10,
    island_edge_alpha: 0.10,
};

/// Fill of a confirm button for something that cannot be undone, and of
/// the end-call button. Nothing else is red.
pub const DESTRUCTIVE: u32 = 0xD2453B;

/// A warning in each appearance: `performanceWarning` of the shell's
/// ShellColorScheme (denial, packages/denial_flutter_sdk/lib/src/theme/
/// shell_color_scheme.dart), whose tiles and widgets show it too. It is kept
/// here by hand, since no file the apps read holds it: change both together.
pub(crate) const WARNING_DARK: u32 = 0xFFCC66;
pub(crate) const WARNING_LIGHT: u32 = 0x7A5900;

/// Fill of the button that places or answers a call. Nothing else is
/// green.
pub const CALL: u32 = 0x3E9B5B;

/// Avatar fills for people without a photo, mid-tones under light
/// initials in either appearance.
const AVATARS: [u32; 8] = [
    0x6E5A8A, 0x4F7A8C, 0x7C6A4E, 0x5B7F62, 0x8A5560, 0x4E6585, 0x6A7B4F, 0x7A5E78,
];

/// The same avatar fill for `key`, a number or a name, every time.
pub fn avatar(key: &str) -> u32 {
    let hash = key
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into()));
    AVATARS[hash as usize % AVATARS.len()]
}

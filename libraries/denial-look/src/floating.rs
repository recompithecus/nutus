//! Geometry shared by every floating group, island and chip; the alphas that
//! go with it are in the palette.

pub const EDGE_WIDTH: f32 = 0.5;
pub const SHADOW_BLUR: f32 = 17.0;
pub const SHADOW_OFFSET_Y: f32 = 4.0;
/// The deeper shadow of an island lifted by a long press: black at this
/// alpha, in either appearance.
pub const LIFT_SHADOW_ALPHA: f32 = 0.35;
pub const LIFT_SHADOW_BLUR: f32 = 21.0;
pub const LIFT_SHADOW_OFFSET_Y: f32 = 7.0;
/// Radius of the blur under glass groups and text fields: two standard
/// deviations, so what scrolls under them reads as shapes, not words.
pub const BACKDROP_BLUR: f32 = 28.0;

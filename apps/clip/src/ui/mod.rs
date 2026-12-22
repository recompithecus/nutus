//! Clip's window: the editor it shares with Markup, as Clip hosts it, with
//! the timeline, playback and the end states; and the recent recordings.

mod app;
mod output;
mod playback;
mod root;
#[cfg(debug_assertions)]
mod scenes;
mod sheets;
mod track;

pub use denial_markup_kit::ui::{Back, MarkupAssets};
pub use root::Root;

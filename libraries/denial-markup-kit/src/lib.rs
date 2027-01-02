//! What Denial's markup editors share: Markup for screenshots and Clip for
//! screen recordings. Marks and how they are hit, drawn and styled; the
//! layout's parts; the view; drafts; the Share list; the clipboard; the
//! shell's command line.

pub mod apps;
pub mod auto;
pub mod cli;
pub mod clipboard;
pub mod crop;
pub mod doc;
pub mod drafts;
pub mod find;
pub mod font;
pub mod geom;
pub mod marks;
pub mod plan;
pub mod raster;
pub mod recent;
// Hiding in pixels lives in denial-privacy, shared with denial-redact.
pub use denial_privacy::pixels as redact;
pub mod save;
pub mod style;
pub mod text;
pub mod ui;
pub mod view;

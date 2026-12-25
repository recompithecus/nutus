//! The AI quota widget for Denial's home screen: a `denial-widget-v1`
//! provider that reads CLIProxyAPI's quota and draws it. Read only.

pub mod board;
mod canvas;
mod fetch;
pub mod lanes;
pub mod log;
mod marks;
pub mod provider;
pub mod quota;
mod settings;
pub mod style;

pub use canvas::Fonts;

/// The reading the previews show, and when it was taken: the figures of the
/// agreed picture.
pub const EXAMPLE: (&str, &str) = (include_str!("example.json"), "2026-10-09T04:45:00Z");

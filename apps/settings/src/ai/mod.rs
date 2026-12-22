//! Settings › AI providers' data: the providers file, edited through
//! Phonewave's `denial-ai-providers` (`doc`, which checks every save against
//! the registry), what the screens show (`view`) and Test connection
//! (`probe`). Built only with the `ai-providers` feature; without it the
//! page says so (`settings/ai`).

pub use denial_ai_providers::doc;
pub mod probe;
pub mod view;

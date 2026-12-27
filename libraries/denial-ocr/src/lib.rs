//! Text in images for Denial's apps: OCR behind a fallback order of
//! providers, and auto-redact rules over the result.
//!
//! ```no_run
//! use denial_ocr::{Chain, Request, Source};
//! let img = image::open("shot.png").unwrap().to_rgba8();
//! let req = Request::redact(None); // This phone unless the user widened it
//! let mut chain = Chain::new(Source::default().entries(req.limit));
//! let read = chain.run(&img, &req, &mut |e| eprintln!("{e:?}")).unwrap();
//! for hit in denial_ocr::redact::find(&read.page.lines) {
//!     let _boxes = denial_ocr::redact::boxes(&hit, img.width(), img.height());
//! }
//! ```
//!
//! Layout: `error` (failure kinds shared with speechd), `engine` (the seam
//! and the request), `chain` (the fallback order), `source` (where the order
//! comes from), `recent` (the record of reads, without text or image),
//! `pipeline` (PP-OCR pre and post-processing), `npu` and `cpu` (where the
//! networks run), `redact` (what to hide).

pub mod chain;
#[cfg(feature = "cpu")]
pub mod cpu;
pub mod engine;
pub mod error;
pub mod npu;
pub mod page;
pub mod pipeline;
pub mod recent;
pub mod redact;
pub mod source;

pub use chain::{Chain, Entry, Event, Read, Skip};
pub use engine::{Engine, Reach, Request};
pub use error::{AllFailed, EngineError};
pub use page::{Line, Page, Quad, Word};
pub use source::Source;

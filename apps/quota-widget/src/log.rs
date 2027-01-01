//! denial-look's warnings, as of a theme file it refuses, in the journal.

use ::log::{LevelFilter, Log, Metadata, Record};

struct Stderr;

impl Log for Stderr {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= ::log::max_level()
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{}: {}", record.target(), record.args());
        }
    }

    fn flush(&self) {}
}

/// Writes warnings to stderr from here on.
pub fn to_stderr() {
    if ::log::set_logger(&Stderr).is_ok() {
        ::log::set_max_level(LevelFilter::Warn);
    }
}

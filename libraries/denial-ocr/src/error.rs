//! Why an engine failed, and why a whole chain failed.
//!
//! The kinds and their codes are speechd's (`phonewave/services/speech/
//! speechd/src/engine.rs`), word for word, so a shared AI-providers crate can
//! take this module whole and both services report the same codes. Nothing
//! here knows about OCR: keep it that way, so the move stays a cut and paste.

use std::fmt;

/// Why an engine failed. `code` is the stable word a caller shows or logs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineError {
    /// No model files, or no runtime library, where the engine looks.
    NoModel(String),
    /// The server or daemon cannot be reached: refused, reset, no socket.
    Unreachable(String),
    /// The request did not finish within the entry's time, or the engine is
    /// busy with other work past that time.
    Timeout(String),
    /// The server refused the key (401, 403), or the key cannot be read.
    Auth(String),
    /// The server asked to slow down (429).
    RateLimited(String),
    /// The server failed (5xx), or the daemon failed inside (an NPU error).
    ServerError(String),
    /// The engine ran and failed: a bad reply, a model error, another 4xx.
    Failed(String),
}

impl EngineError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoModel(_) => "no-model",
            Self::Unreachable(_) => "engine-unreachable",
            Self::Timeout(_) => "engine-timeout",
            Self::Auth(_) => "engine-auth",
            Self::RateLimited(_) => "engine-rate-limited",
            Self::ServerError(_) => "engine-server-error",
            Self::Failed(_) => "engine-failed",
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::NoModel(m)
            | Self::Unreachable(m)
            | Self::Timeout(m)
            | Self::Auth(m)
            | Self::RateLimited(m)
            | Self::ServerError(m)
            | Self::Failed(m) => m,
        }
    }
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.message())
    }
}

impl std::error::Error for EngineError {}

/// Every allowed entry failed; one error per entry tried, in order. Empty
/// when no entry was allowed to run at all.
#[derive(Clone, Debug, PartialEq)]
pub struct AllFailed(pub Vec<(String, EngineError)>);

impl AllFailed {
    /// The code of the last entry's failure: the one closest to the phone.
    /// `no-allowed-engine` when the limit left no entry to try.
    pub fn code(&self) -> &'static str {
        self.0.last().map_or("no-allowed-engine", |(_, e)| e.code())
    }

    pub fn message(&self) -> String {
        if self.0.is_empty() {
            return "no engine is allowed for this request".into();
        }
        let parts: Vec<String> = self.0.iter().map(|(l, e)| format!("{l}: {e}")).collect();
        parts.join("; ")
    }

    /// The routes tried, in order.
    pub fn tried(&self) -> Vec<&str> {
        self.0.iter().map(|(l, _)| l.as_str()).collect()
    }
}

impl fmt::Display for AllFailed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.message())
    }
}

impl std::error::Error for AllFailed {}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same codes as speechd's engine.rs test, so the two stay one list.
    #[test]
    fn error_codes_match_speechd() {
        let codes: Vec<_> = [
            EngineError::NoModel(String::new()),
            EngineError::Unreachable(String::new()),
            EngineError::Timeout(String::new()),
            EngineError::Auth(String::new()),
            EngineError::RateLimited(String::new()),
            EngineError::ServerError(String::new()),
            EngineError::Failed(String::new()),
        ]
        .iter()
        .map(EngineError::code)
        .collect();
        assert_eq!(
            codes,
            [
                "no-model",
                "engine-unreachable",
                "engine-timeout",
                "engine-auth",
                "engine-rate-limited",
                "engine-server-error",
                "engine-failed"
            ]
        );
    }

    #[test]
    fn empty_all_failed_means_nothing_was_allowed() {
        assert_eq!(AllFailed(Vec::new()).code(), "no-allowed-engine");
        let one = AllFailed(vec![("a".into(), EngineError::Timeout("busy".into()))]);
        assert_eq!(one.code(), "engine-timeout");
        assert_eq!(one.message(), "a: engine-timeout: busy");
    }
}

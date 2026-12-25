//! Reading the router: one GET, on a thread of its own.

use std::time::Duration;

use crate::board::Trouble;
use crate::quota::Reading;

/// More than any reading has.
const MAX_BYTES: u64 = 1 << 20;

/// Asks `url` for a reading and hands the answer to `done`.
pub fn read(
    url: String,
    timeout: Duration,
    done: impl FnOnce(Result<Reading, Trouble>) + Send + 'static,
) {
    std::thread::spawn(move || {
        let answer = body(&url, timeout)
            .inspect_err(|error| eprintln!("quota widget: {url}: {error}"))
            .map_err(|_| Trouble::Unreachable)
            .and_then(|body| Reading::parse(&body).ok_or(Trouble::Unreadable));
        done(answer);
    });
}

fn body(url: &str, timeout: Duration) -> Result<String, ureq::Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into();
    agent
        .get(url)
        .header("Accept", "application/json")
        .call()?
        .body_mut()
        .with_config()
        .limit(MAX_BYTES)
        .read_to_string()
}

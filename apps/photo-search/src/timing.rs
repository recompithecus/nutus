//! Service timing, independent of display theme and animation speed.
use std::time::Duration;

const fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

pub const MODEL_IDLE: Duration = ms(30_000);
pub const ENCODE_TIMEOUT: Duration = ms(1_500);
pub const OCR_TIMEOUT: Duration = ms(3_000);
pub const RESCAN: Duration = ms(60_000);
pub const WATCH_DEBOUNCE: Duration = ms(75);
pub const NEXT_FILE: Duration = ms(40);
pub const POLL: Duration = ms(2_000);
pub const POWER_RECHECK: Duration = ms(60_000);
pub const THERMAL_HOT: Duration = ms(5_000);
pub const THERMAL_COOL: Duration = ms(10_000);
pub const THERMAL_SAMPLE: Duration = ms(1_000);
pub const RETRY_BUSY: Duration = ms(1_000);
pub const BACKOFF: Duration = ms(5_000);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_completed_work_keeps_models_loaded() {
        assert_eq!(MODEL_IDLE.as_secs(), 30);
        assert!(NEXT_FILE < RETRY_BUSY);
        assert!(POLL >= RETRY_BUSY && BACKOFF >= RETRY_BUSY);
    }
}

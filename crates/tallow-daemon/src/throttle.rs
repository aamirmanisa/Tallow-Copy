use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

/// Token-bucket bandwidth throttle.
///
/// Tokens refill at `bytes_per_sec` rate. The bucket starts full (capacity = bytes_per_sec)
/// allowing an initial burst. Tokens are consumed before I/O operations; if insufficient
/// tokens exist, the caller waits (via sleep) until tokens refill.
///
/// A limit of 0 means "unlimited" — `consume` always returns immediately.
pub struct Throttle {
    inner: Mutex<ThrottleInner>,
}

struct ThrottleInner {
    tokens: f64,
    bytes_per_sec: u64,
    last_refill: Instant,
}

impl Throttle {
    /// Create a new throttle with the given bytes-per-second limit.
    /// Pass 0 for unlimited throughput.
    pub fn new(bytes_per_sec: u64) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(ThrottleInner {
                tokens: bytes_per_sec as f64,
                bytes_per_sec,
                last_refill: Instant::now(),
            }),
        })
    }

    /// Consume `bytes` tokens, waiting if necessary until tokens are available.
    /// If `bytes_per_sec` is 0 (unlimited), returns immediately.
    pub async fn consume(&self, _bytes: u64) {
        // stub — tests will fail until implementation is written
    }

    /// Get the current bytes_per_sec limit (for logging/monitoring).
    pub async fn rate(&self) -> u64 {
        self.inner.lock().await.bytes_per_sec
    }
}

// ---------------------------------------------------------------------------
// Time-of-day schedule
// ---------------------------------------------------------------------------

/// A throttle whose rate depends on the current time of day.
pub struct ScheduledThrottle {
    _default_throttle: Arc<Throttle>,
    _windows: Vec<TimeWindow>,
}

struct TimeWindow {
    start_hour: u8,
    start_min: u8,
    end_hour: u8,
    end_min: u8,
    throttle: Arc<Throttle>,
}

impl ScheduledThrottle {
    /// Create from the default rate and a list of time window overrides.
    /// Each override: (start "HH:MM", end "HH:MM", bytes_per_sec).
    /// Windows CAN cross midnight (e.g., "22:00" to "06:00").
    pub fn new(
        default_limit: u64,
        windows: &[(String, String, u64)],
    ) -> anyhow::Result<Self> {
        // stub — tests will fail until implementation is written
        Ok(Self {
            _default_throttle: Throttle::new(default_limit),
            _windows: Vec::new(),
        })
    }

    /// Return the correct throttle for the current time, then call .consume().
    pub async fn consume(&self, bytes: u64) {
        // stub
        let _ = bytes;
    }

    #[allow(dead_code)]
    fn active_throttle(&self) -> &Arc<Throttle> {
        &self._default_throttle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // -----------------------------------------------------------------------
    // Test 1: Throttle::new(1024) creates with 1024 bytes/sec and initial capacity
    // -----------------------------------------------------------------------
    #[test]
    fn test_new_throttle_has_correct_capacity() {
        let t = Throttle::new(1024);
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let inner = t.inner.lock().await;
            assert_eq!(inner.tokens, 1024.0, "initial tokens should equal bytes_per_sec");
            assert_eq!(inner.bytes_per_sec, 1024);
        });
    }

    // -----------------------------------------------------------------------
    // Test 2: throttle.consume(512) succeeds immediately when tokens available
    // -----------------------------------------------------------------------
    #[test]
    fn test_consume_small_amount_returns_immediately() {
        let t = Throttle::new(1024);
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let start = Instant::now();
            t.consume(512).await;
            let elapsed = start.elapsed();
            assert!(elapsed.as_millis() < 50, "small consume should be nearly instant, got {}ms", elapsed.as_millis());
        });
    }

    // -----------------------------------------------------------------------
    // Test 3: throttle.consume(2048) with limit=1024 waits ~1 second
    // -----------------------------------------------------------------------
    #[test]
    fn test_consume_large_amount_waits_for_tokens() {
        let t = Throttle::new(1024);
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let start = Instant::now();
            t.consume(2048).await;
            let elapsed = start.elapsed();
            // Should wait roughly (2048-1024)/1024 = 1 second
            assert!(elapsed.as_millis() >= 800, "large consume should wait ~1s, got {}ms", elapsed.as_millis());
            assert!(elapsed.as_millis() <= 1500, "wait should be roughly 1s, got {}ms", elapsed.as_millis());
        });
    }

    // -----------------------------------------------------------------------
    // Test 4: Throttle with limit=0 (unlimited) always returns immediately
    // -----------------------------------------------------------------------
    #[test]
    fn test_unlimited_throttle_returns_immediately() {
        let t = Throttle::new(0);
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let start = Instant::now();
            t.consume(1_000_000_000).await; // huge amount
            let elapsed = start.elapsed();
            assert!(elapsed.as_millis() < 50, "unlimited should return immediately, got {}ms", elapsed.as_millis());
        });
    }

    // -----------------------------------------------------------------------
    // Test 5: consume(0) is a no-op (does not lock or sleep)
    // -----------------------------------------------------------------------
    #[test]
    fn test_consume_zero_is_noop() {
        let t = Throttle::new(1024);
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let start = Instant::now();
            t.consume(0).await;
            let elapsed = start.elapsed();
            assert!(elapsed.as_millis() < 5, "consume(0) should be instant, got {}ms", elapsed.as_millis());
        });
    }

    // -----------------------------------------------------------------------
    // Test 6: Time-of-day schedule: different windows select correctly
    // -----------------------------------------------------------------------
    #[test]
    fn test_scheduled_throttle_creation() {
        let windows = vec![
            ("22:00".to_string(), "06:00".to_string(), 0u64),    // overnight unlimited
            ("06:00".to_string(), "22:00".to_string(), 1_048_576), // day 1MB/s
        ];
        let result = ScheduledThrottle::new(1_048_576, &windows);
        assert!(result.is_ok(), "ScheduledThrottle::new should succeed with valid windows");
    }

    // -----------------------------------------------------------------------
    // Test 7: Scheduler selects default when no window matches
    // -----------------------------------------------------------------------
    #[test]
    fn test_scheduled_with_no_windows_uses_default() {
        let result = ScheduledThrottle::new(500_000, &[]);
        assert!(result.is_ok());
        let st = result.unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            // Should not panic
            st.consume(100).await;
        });
    }

    // -----------------------------------------------------------------------
    // Test 8: Invalid schedule format returns Err
    // -----------------------------------------------------------------------
    #[test]
    fn test_invalid_schedule_format_returns_error() {
        let windows = vec![
            ("not-a-time".to_string(), "06:00".to_string(), 1024u64),
        ];
        let result = ScheduledThrottle::new(1024, &windows);
        assert!(result.is_err(), "invalid time format should return Err");
    }

    // -----------------------------------------------------------------------
    // Test 9: rate() returns correct bytes_per_sec
    // -----------------------------------------------------------------------
    #[test]
    fn test_rate_returns_correct_limit() {
        let t = Throttle::new(500_000);
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            assert_eq!(t.rate().await, 500_000);
        });
    }
}

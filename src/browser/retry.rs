//! Retry logic with configurable backoff for browser operations.
//!
//! Provides `.with_retry()` wrapper functionality:
//! - `RetryConfig`: max retries + backoff strategy
//! - `BackoffStrategy`: exponential, linear, or fixed delay
//! - `retry_with_backoff`: async retry wrapper with retryable error classification

use std::time::Duration;

use crate::browser::error::{BrowserError, NavigationError};

// ── Backoff Strategy ────────────────────────────────────────────────────────

/// Backoff strategy for retry delays between attempts.
#[derive(Debug, Clone)]
pub enum BackoffStrategy {
    /// Exponential backoff: delay = min(initial_ms * multiplier^attempt, max_ms) +/- jitter.
    Exponential {
        initial_ms: u64,
        multiplier: f64,
        max_ms: u64,
    },
    /// Linear backoff: delay = interval_ms * (attempt + 1).
    Linear { interval_ms: u64 },
    /// Fixed delay between retries.
    Fixed { interval_ms: u64 },
}

impl BackoffStrategy {
    /// Calculate the delay in milliseconds for a given attempt number (0-based).
    pub fn delay_for(&self, attempt: u32) -> u64 {
        match self {
            BackoffStrategy::Exponential {
                initial_ms,
                multiplier,
                max_ms,
            } => {
                let base = (*initial_ms as f64) * multiplier.powi(attempt as i32);
                let capped = base.min(*max_ms as f64) as u64;

                // Add jitter: +/- 10%
                let jitter_range = capped / 10;
                if jitter_range > 0 {
                    let jitter = (rand::random::<u64>() % (jitter_range * 2 + 1)) as i64
                        - jitter_range as i64;
                    (capped as i64 + jitter).max(0) as u64
                } else {
                    capped
                }
            }
            BackoffStrategy::Linear { interval_ms } => {
                interval_ms * (attempt as u64 + 1)
            }
            BackoffStrategy::Fixed { interval_ms } => *interval_ms,
        }
    }
}

// ── Retry Config ────────────────────────────────────────────────────────────

/// Configuration for retry behavior.
#[derive(Debug, Clone)]
pub struct RetryConfig {
    /// Maximum number of retries (total attempts = max_retries + 1).
    pub max_retries: u32,
    /// Backoff strategy for delays between retries.
    pub backoff: BackoffStrategy,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            max_retries: 3,
            backoff: BackoffStrategy::Exponential {
                initial_ms: 100,
                multiplier: 2.0,
                max_ms: 5000,
            },
        }
    }
}

// ── Error Classification ────────────────────────────────────────────────────

/// Determine if a BrowserError is retryable.
///
/// Retryable errors are transient failures that may succeed on retry:
/// - ConnectionFailed, Timeout, ProcessCrashed
/// - NavigationFailed with Timeout variant
///
/// Non-retryable errors are permanent failures:
/// - CdpError, ElementNotFound, ContextClosed
/// - RobotsTxtDisallowed, RateLimitExceeded, DownloadFailed
/// - NavigationFailed with DnsFailure, SslError, ConnectionRefused
pub fn is_retryable(err: &BrowserError) -> bool {
    match err {
        BrowserError::ConnectionFailed(_) => true,
        BrowserError::Timeout { .. } => true,
        BrowserError::ProcessCrashed(_) => true,
        BrowserError::NavigationFailed(nav_err) => matches!(nav_err, NavigationError::Timeout),
        BrowserError::CdpError { .. } => false,
        BrowserError::ElementNotFound { .. } => false,
        BrowserError::ContextClosed => false,
        BrowserError::RobotsTxtDisallowed(_) => false,
        BrowserError::RateLimitExceeded(_) => false,
        BrowserError::DownloadFailed(_) => false,
        BrowserError::JsonError(_) => false,
        BrowserError::FileNotFound(_) => false,
        BrowserError::ShadowRootNotFound => false,
        BrowserError::IframeAccessDenied { .. } => false,
        BrowserError::InterceptError(_) => false,
        BrowserError::FetchDomainError { .. } => false,
        BrowserError::PoolError(_) => true,
        BrowserError::PoolExhausted => true,
        BrowserError::SessionError(_) => false,
        BrowserError::StorageError(_) => false,
        BrowserError::EncryptionError(_) => false,
        BrowserError::AuthError(_) => false,
        BrowserError::CaptchaError(_) => false,
        BrowserError::CaptchaSolveTimeout => false,
        BrowserError::CaptchaNotFound => false,
        BrowserError::ActionFailed(_) => false,
        BrowserError::ChecksumMismatch { .. } => false,
    }
}

// ── Retry Function ──────────────────────────────────────────────────────────

/// Execute an async operation with retry logic.
///
/// Retries the operation up to `config.max_retries` times on retryable errors,
/// with delays determined by the configured backoff strategy.
/// Non-retryable errors cause immediate failure.
///
/// # Example
/// ```ignore
/// let result = retry_with_backoff(
///     || async { page.navigate("https://example.com").await },
///     &RetryConfig::default(),
/// ).await;
/// ```
pub async fn retry_with_backoff<F, Fut, T>(
    mut f: F,
    config: &RetryConfig,
) -> Result<T, BrowserError>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, BrowserError>>,
{
    let mut last_err = None;
    for attempt in 0..=config.max_retries {
        match f().await {
            Ok(v) => return Ok(v),
            Err(e) => {
                if attempt == config.max_retries {
                    return Err(e);
                }
                // Don't retry non-retryable errors
                if !is_retryable(&e) {
                    return Err(e);
                }
                let delay = config.backoff.delay_for(attempt);
                tokio::time::sleep(Duration::from_millis(delay)).await;
                last_err = Some(e);
            }
        }
    }
    Err(last_err.unwrap())
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    // ── Backoff delay tests ─────────────────────────────────────────────

    #[test]
    fn exponential_backoff_delays() {
        let strategy = BackoffStrategy::Exponential {
            initial_ms: 100,
            multiplier: 2.0,
            max_ms: 5000,
        };

        // Test without jitter influence by checking approximate ranges
        // attempt 0: 100ms +/- 10%
        let d0 = strategy.delay_for(0);
        assert!(d0 >= 90 && d0 <= 110, "attempt 0 should be ~100ms, got {d0}");

        // attempt 1: 200ms +/- 10%
        let d1 = strategy.delay_for(1);
        assert!(
            d1 >= 180 && d1 <= 220,
            "attempt 1 should be ~200ms, got {d1}"
        );

        // attempt 2: 400ms +/- 10%
        let d2 = strategy.delay_for(2);
        assert!(
            d2 >= 360 && d2 <= 440,
            "attempt 2 should be ~400ms, got {d2}"
        );

        // attempt 10: should be capped at 5000ms +/- 10%
        let d10 = strategy.delay_for(10);
        assert!(
            d10 >= 4500 && d10 <= 5500,
            "attempt 10 should be capped at ~5000ms, got {d10}"
        );
    }

    #[test]
    fn linear_backoff_delays() {
        let strategy = BackoffStrategy::Linear { interval_ms: 100 };

        assert_eq!(strategy.delay_for(0), 100); // 100 * (0+1) = 100
        assert_eq!(strategy.delay_for(1), 200); // 100 * (1+1) = 200
        assert_eq!(strategy.delay_for(2), 300); // 100 * (2+1) = 300
        assert_eq!(strategy.delay_for(4), 500); // 100 * (4+1) = 500
    }

    #[test]
    fn fixed_backoff_delays() {
        let strategy = BackoffStrategy::Fixed { interval_ms: 250 };

        assert_eq!(strategy.delay_for(0), 250);
        assert_eq!(strategy.delay_for(1), 250);
        assert_eq!(strategy.delay_for(5), 250);
        assert_eq!(strategy.delay_for(100), 250);
    }

    // ── Error classification tests ──────────────────────────────────────

    #[test]
    fn is_retryable_classification() {
        // Retryable
        assert!(is_retryable(&BrowserError::ConnectionFailed(
            "ws failed".into()
        )));
        assert!(is_retryable(&BrowserError::Timeout {
            operation: "navigate",
            detail: "30s".into(),
        }));
        assert!(is_retryable(&BrowserError::ProcessCrashed(
            "signal 11".into()
        )));
        assert!(is_retryable(&BrowserError::NavigationFailed(
            NavigationError::Timeout
        )));

        // NOT retryable
        assert!(!is_retryable(&BrowserError::CdpError {
            code: -32601,
            message: "not found".into(),
        }));
        assert!(!is_retryable(&BrowserError::ElementNotFound {
            selector: "div".into(),
        }));
        assert!(!is_retryable(&BrowserError::ContextClosed));
        assert!(!is_retryable(&BrowserError::RobotsTxtDisallowed(
            "/private".into()
        )));
        assert!(!is_retryable(&BrowserError::RateLimitExceeded(
            "example.com".into()
        )));
        assert!(!is_retryable(&BrowserError::DownloadFailed(
            "404".into()
        )));
        assert!(!is_retryable(&BrowserError::JsonError(
            "parse error".into()
        )));
    }

    #[test]
    fn navigation_dns_failure_not_retryable() {
        assert!(!is_retryable(&BrowserError::NavigationFailed(
            NavigationError::DnsFailure("bad host".into())
        )));
    }

    #[test]
    fn navigation_ssl_error_not_retryable() {
        assert!(!is_retryable(&BrowserError::NavigationFailed(
            NavigationError::SslError("cert expired".into())
        )));
    }

    #[test]
    fn navigation_connection_refused_not_retryable() {
        assert!(!is_retryable(&BrowserError::NavigationFailed(
            NavigationError::ConnectionRefused
        )));
    }

    // ── Async retry tests ───────────────────────────────────────────────

    #[tokio::test]
    async fn retry_succeeds_after_failure() {
        let attempts = Arc::new(AtomicU32::new(0));
        let attempts_clone = attempts.clone();

        let config = RetryConfig {
            max_retries: 3,
            backoff: BackoffStrategy::Fixed { interval_ms: 1 }, // minimal delay for testing
        };

        let result = retry_with_backoff(
            || {
                let a = attempts_clone.clone();
                async move {
                    let count = a.fetch_add(1, Ordering::SeqCst);
                    if count < 2 {
                        // Fail first 2 attempts
                        Err(BrowserError::ConnectionFailed("temporary".into()))
                    } else {
                        // Succeed on 3rd attempt
                        Ok(42u32)
                    }
                }
            },
            &config,
        )
        .await;

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 42);
        assert_eq!(attempts.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn retry_gives_up_after_max() {
        let attempts = Arc::new(AtomicU32::new(0));
        let attempts_clone = attempts.clone();

        let config = RetryConfig {
            max_retries: 2,
            backoff: BackoffStrategy::Fixed { interval_ms: 1 },
        };

        let result: Result<u32, BrowserError> = retry_with_backoff(
            || {
                let a = attempts_clone.clone();
                async move {
                    a.fetch_add(1, Ordering::SeqCst);
                    Err(BrowserError::ConnectionFailed("permanent".into()))
                }
            },
            &config,
        )
        .await;

        assert!(result.is_err());
        // max_retries=2 means 3 total attempts (0, 1, 2)
        assert_eq!(attempts.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn retry_stops_on_non_retryable_error() {
        let attempts = Arc::new(AtomicU32::new(0));
        let attempts_clone = attempts.clone();

        let config = RetryConfig {
            max_retries: 5,
            backoff: BackoffStrategy::Fixed { interval_ms: 1 },
        };

        let result: Result<u32, BrowserError> = retry_with_backoff(
            || {
                let a = attempts_clone.clone();
                async move {
                    a.fetch_add(1, Ordering::SeqCst);
                    // Non-retryable error — should stop immediately
                    Err(BrowserError::ElementNotFound {
                        selector: "div".into(),
                    })
                }
            },
            &config,
        )
        .await;

        assert!(result.is_err());
        // Should stop after first attempt (non-retryable)
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn default_retry_config() {
        let config = RetryConfig::default();
        assert_eq!(config.max_retries, 3);
        assert!(matches!(
            config.backoff,
            BackoffStrategy::Exponential {
                initial_ms: 100,
                multiplier,
                max_ms: 5000,
            } if (multiplier - 2.0).abs() < f64::EPSILON
        ));
    }
}

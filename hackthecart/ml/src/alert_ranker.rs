//! Personalized alert ranker.
//!
//! Uses an exponentially-weighted moving average (EWMA) of click vs.
//! ignore feedback to score per-category and per-store affinities for each
//! user. Suppresses alerts that score below a threshold and caps the
//! number of alerts sent per user per day.

use std::collections::HashMap;

const EWMA_ALPHA: f64 = 0.2;
const SUPPRESS_THRESHOLD: f64 = 0.15;
const DEFAULT_MAX_PER_DAY: u32 = 10;
const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Debug, Clone, Default)]
pub struct UserPreferences {
    pub category_weights: HashMap<String, f64>,
    pub store_weights: HashMap<i64, f64>,
    pub discount_threshold: f64,
    pub time_of_day_preference: Option<u8>,
}

#[derive(Debug, Clone)]
pub struct Alert {
    pub user_id: i64,
    pub product_id: i64,
    pub category: String,
    pub store_id: i64,
    pub discount_percent: f64,
    pub timestamp: i64,
}

#[derive(Debug, Default, Clone)]
struct DailyCounter {
    day: i64,
    count: u32,
}

pub struct AlertRanker {
    user_preferences: HashMap<i64, UserPreferences>,
    sent_today: HashMap<i64, DailyCounter>,
    max_per_day: u32,
}

impl Default for AlertRanker {
    fn default() -> Self {
        Self::new()
    }
}

impl AlertRanker {
    pub fn new() -> Self {
        Self {
            user_preferences: HashMap::new(),
            sent_today: HashMap::new(),
            max_per_day: DEFAULT_MAX_PER_DAY,
        }
    }

    pub fn with_max_per_day(mut self, n: u32) -> Self {
        self.max_per_day = n;
        self
    }

    pub fn user_preferences(&self, user_id: i64) -> Option<&UserPreferences> {
        self.user_preferences.get(&user_id)
    }

    fn ewma(prev: f64, target: f64) -> f64 {
        EWMA_ALPHA * target + (1.0 - EWMA_ALPHA) * prev
    }

    pub fn record_click(&mut self, user_id: i64, alert: &Alert) {
        let prefs = self.user_preferences.entry(user_id).or_default();
        let cat = prefs
            .category_weights
            .entry(alert.category.clone())
            .or_insert(0.5);
        *cat = Self::ewma(*cat, 1.0);
        let store = prefs.store_weights.entry(alert.store_id).or_insert(0.5);
        *store = Self::ewma(*store, 1.0);
    }

    pub fn record_ignore(&mut self, user_id: i64, alert: &Alert) {
        let prefs = self.user_preferences.entry(user_id).or_default();
        let cat = prefs
            .category_weights
            .entry(alert.category.clone())
            .or_insert(0.5);
        *cat = Self::ewma(*cat, 0.0);
        let store = prefs.store_weights.entry(alert.store_id).or_insert(0.5);
        *store = Self::ewma(*store, 0.0);
    }

    /// Score in [0, 1]. Combines category affinity, store affinity, and
    /// discount magnitude.
    pub fn score_alert(&self, user_id: i64, alert: &Alert) -> f64 {
        let prefs = match self.user_preferences.get(&user_id) {
            Some(p) => p,
            None => {
                // Cold start: rely entirely on discount magnitude.
                return (alert.discount_percent / 100.0).clamp(0.0, 1.0) * 0.5;
            }
        };
        let cat = *prefs.category_weights.get(&alert.category).unwrap_or(&0.5);
        let store = *prefs.store_weights.get(&alert.store_id).unwrap_or(&0.5);
        let discount = (alert.discount_percent / 100.0).clamp(0.0, 1.0);
        let raw = 0.45 * cat + 0.35 * store + 0.20 * discount;
        raw.clamp(0.0, 1.0)
    }

    /// Returns true if the alert should be sent: it scores above the
    /// suppression threshold and the per-day cap has not been reached.
    /// On true, increments the per-day counter.
    pub fn should_send(&mut self, user_id: i64, alert: &Alert) -> bool {
        let score = self.score_alert(user_id, alert);
        if score < SUPPRESS_THRESHOLD {
            return false;
        }

        let day = alert.timestamp / SECONDS_PER_DAY;
        let counter = self.sent_today.entry(user_id).or_default();
        if counter.day != day {
            counter.day = day;
            counter.count = 0;
        }
        if counter.count >= self.max_per_day {
            return false;
        }
        counter.count += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alert(user_id: i64, cat: &str) -> Alert {
        Alert {
            user_id,
            product_id: 1,
            category: cat.to_string(),
            store_id: 10,
            discount_percent: 30.0,
            timestamp: 1_700_000_000,
        }
    }

    #[test]
    fn click_increases_score() {
        let mut r = AlertRanker::new();
        let a = alert(1, "snacks");
        let initial = r.score_alert(1, &a);
        for _ in 0..5 {
            r.record_click(1, &a);
        }
        let after = r.score_alert(1, &a);
        assert!(after > initial);
    }

    #[test]
    fn ignore_decreases_score() {
        let mut r = AlertRanker::new();
        let a = alert(1, "snacks");
        for _ in 0..3 {
            r.record_click(1, &a);
        }
        let high = r.score_alert(1, &a);
        for _ in 0..10 {
            r.record_ignore(1, &a);
        }
        let low = r.score_alert(1, &a);
        assert!(low < high);
    }

    #[test]
    fn suppresses_below_threshold() {
        let mut r = AlertRanker::new();
        let a = Alert {
            user_id: 1,
            product_id: 1,
            category: "x".to_string(),
            store_id: 1,
            discount_percent: 0.0,
            timestamp: 1_700_000_000,
        };
        for _ in 0..50 {
            r.record_ignore(1, &a);
        }
        assert!(!r.should_send(1, &a));
    }

    #[test]
    fn caps_per_day() {
        let mut r = AlertRanker::new().with_max_per_day(3);
        let a = alert(1, "snacks");
        for _ in 0..10 {
            r.record_click(1, &a);
        }
        let mut sent = 0;
        for _ in 0..10 {
            if r.should_send(1, &a) {
                sent += 1;
            }
        }
        assert_eq!(sent, 3);
    }
}

//! Shrinkflation detection via CUSUM change-point detection on the
//! per-unit price time series, cross-validated against title NER size
//! token changes.

#[derive(Debug, Clone)]
pub struct SizePricePoint {
    pub timestamp: i64,
    /// Numeric size (e.g. grams, ml). 0.0 if unknown.
    pub size: f64,
    pub price: f64,
    /// Optional raw size token from the title (e.g. "500g", "12oz").
    pub size_token: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ShrinkflationEvent {
    pub product_id: i64,
    pub change_index: usize,
    pub old_size: f64,
    pub new_size: f64,
    pub old_price_per_unit: f64,
    pub new_price_per_unit: f64,
    pub confidence: f64,
    pub corroborated_by_ner: bool,
}

pub struct ShrinkflationDetector {
    /// CUSUM threshold expressed in units of std-dev of the baseline.
    pub threshold: f64,
}

impl Default for ShrinkflationDetector {
    fn default() -> Self {
        Self { threshold: 4.0 }
    }
}

impl ShrinkflationDetector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_threshold(mut self, t: f64) -> Self {
        self.threshold = t;
        self
    }

    fn unit_price(p: &SizePricePoint) -> f64 {
        if p.size > 0.0 {
            p.price / p.size
        } else {
            p.price
        }
    }

    /// Run CUSUM over the unit-price series and return all change points.
    pub fn detect(&self, product_id: i64, series: &[SizePricePoint]) -> Vec<ShrinkflationEvent> {
        if series.len() < 4 {
            return vec![];
        }

        let unit_prices: Vec<f64> = series.iter().map(Self::unit_price).collect();
        let n = unit_prices.len();
        let mean: f64 = unit_prices.iter().sum::<f64>() / n as f64;
        let var: f64 =
            unit_prices.iter().map(|p| (p - mean).powi(2)).sum::<f64>() / n as f64;
        let std = var.sqrt().max(1e-9);

        let k = 0.5 * std;
        let mut s_pos = 0.0;
        let mut s_neg = 0.0;
        let mut events = Vec::new();

        for i in 1..n {
            let diff = unit_prices[i] - mean;
            s_pos = (s_pos + diff - k).max(0.0);
            s_neg = (s_neg - diff - k).max(0.0);

            if s_pos > self.threshold * std || s_neg > self.threshold * std {
                let old = &series[i - 1];
                let new = &series[i];
                let size_changed = (old.size - new.size).abs() > 1e-9;
                let token_changed = match (&old.size_token, &new.size_token) {
                    (Some(a), Some(b)) => a != b,
                    (None, Some(_)) | (Some(_), None) => true,
                    _ => false,
                };
                let confidence = ((s_pos.max(s_neg)) / (self.threshold * std)).min(1.0);
                if size_changed || token_changed {
                    events.push(ShrinkflationEvent {
                        product_id,
                        change_index: i,
                        old_size: old.size,
                        new_size: new.size,
                        old_price_per_unit: unit_prices[i - 1],
                        new_price_per_unit: unit_prices[i],
                        confidence,
                        corroborated_by_ner: token_changed,
                    });
                }
                s_pos = 0.0;
                s_neg = 0.0;
            }
        }

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_size_drop() {
        let series = vec![
            SizePricePoint { timestamp: 1, size: 500.0, price: 5.0, size_token: Some("500g".into()) },
            SizePricePoint { timestamp: 2, size: 500.0, price: 5.0, size_token: Some("500g".into()) },
            SizePricePoint { timestamp: 3, size: 500.0, price: 5.0, size_token: Some("500g".into()) },
            SizePricePoint { timestamp: 4, size: 400.0, price: 5.0, size_token: Some("400g".into()) },
            SizePricePoint { timestamp: 5, size: 400.0, price: 5.0, size_token: Some("400g".into()) },
            SizePricePoint { timestamp: 6, size: 400.0, price: 5.0, size_token: Some("400g".into()) },
        ];
        let det = ShrinkflationDetector::new().with_threshold(1.0);
        let events = det.detect(42, &series);
        assert!(!events.is_empty());
        assert!(events.iter().any(|e| e.corroborated_by_ner));
    }

    #[test]
    fn no_events_for_stable_series() {
        let series: Vec<SizePricePoint> = (0..20)
            .map(|i| SizePricePoint {
                timestamp: i,
                size: 500.0,
                price: 5.0,
                size_token: Some("500g".into()),
            })
            .collect();
        let det = ShrinkflationDetector::new();
        assert!(det.detect(1, &series).is_empty());
    }
}

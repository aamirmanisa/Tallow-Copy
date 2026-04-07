use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProductId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StoreId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UserId(pub uuid::Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HouseholdId(pub uuid::Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BrandId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Cents(pub i64);

impl Cents {
    pub fn to_dollars(&self) -> f64 { self.0 as f64 / 100.0 }
    pub fn zero() -> Self { Cents(0) }
    pub fn from_dollars(d: f64) -> Self { Cents((d * 100.0).round() as i64) }
}

impl fmt::Display for Cents {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "${:.2}", self.to_dollars())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Zip(pub String);

impl Zip {
    pub fn new(s: impl Into<String>) -> Result<Self, String> {
        let s = s.into();
        if s.len() == 5 && s.chars().all(|c| c.is_ascii_digit()) {
            Ok(Zip(s))
        } else if s.len() == 10 && s.chars().nth(5) == Some('-') {
            Ok(Zip(s))
        } else {
            Err(format!("invalid ZIP: {s}"))
        }
    }
    pub fn as_str(&self) -> &str { &self.0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Currency {
    USD, CAD, GBP, EUR, AUD, MXN, JPY,
}

impl Default for Currency {
    fn default() -> Self { Currency::USD }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cents_display() {
        assert_eq!(format!("{}", Cents(1234)), "$12.34");
        assert_eq!(format!("{}", Cents(0)), "$0.00");
        assert_eq!(format!("{}", Cents(99)), "$0.99");
    }

    #[test]
    fn cents_conversion() {
        assert_eq!(Cents::from_dollars(12.34).0, 1234);
        assert_eq!(Cents(1234).to_dollars(), 12.34);
    }

    #[test]
    fn zip_validates_format() {
        assert!(Zip::new("77406").is_ok());
        assert!(Zip::new("77406-1234").is_ok());
        assert!(Zip::new("abcde").is_err());
        assert!(Zip::new("123").is_err());
    }
}

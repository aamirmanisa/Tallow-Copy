//! Haversine distance utilities.
//!
//! All distances are in miles unless otherwise stated.

/// Mean Earth radius in miles.
pub const EARTH_RADIUS_MI: f64 = 3958.7613;
/// Mean Earth radius in meters.
pub const EARTH_RADIUS_M: f64 = 6_371_008.8;

/// Great-circle distance between two points in miles.
pub fn distance_miles(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> f64 {
    let (lat1r, lat2r) = (lat1.to_radians(), lat2.to_radians());
    let dlat = (lat2 - lat1).to_radians();
    let dlng = (lng2 - lng1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1r.cos() * lat2r.cos() * (dlng / 2.0).sin().powi(2);
    let c = 2.0 * a.sqrt().asin();
    EARTH_RADIUS_MI * c
}

/// Distance in meters.
pub fn distance_meters(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> f64 {
    distance_miles(lat1, lng1, lat2, lng2) * 1609.344
}

/// Bounding box (min_lat, max_lat, min_lng, max_lng) for radius search in miles.
/// Used to pre-filter candidates with cheap inequality checks before haversine.
pub fn bounding_box(lat: f64, lng: f64, radius_mi: f64) -> (f64, f64, f64, f64) {
    let lat_delta = radius_mi / 69.0; // 1 degree latitude ~= 69 miles
    let lng_delta = radius_mi / (69.0 * lat.to_radians().cos().abs().max(1e-9));
    (
        lat - lat_delta,
        lat + lat_delta,
        lng - lng_delta,
        lng + lng_delta,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nyc_to_la_distance() {
        // NYC: 40.7128, -74.0060   LA: 34.0522, -118.2437
        let d = distance_miles(40.7128, -74.0060, 34.0522, -118.2437);
        assert!((d - 2445.0).abs() < 10.0, "expected ~2445 mi, got {d}");
    }

    #[test]
    fn zero_distance() {
        let d = distance_miles(37.0, -122.0, 37.0, -122.0);
        assert!(d < 1e-6);
    }

    #[test]
    fn fifty_meters_short() {
        // Two points ~50m apart in SF
        let d = distance_meters(37.7749, -122.4194, 37.77535, -122.4194);
        assert!(d > 40.0 && d < 60.0, "expected ~50m, got {d}");
    }

    #[test]
    fn bounding_box_contains_point() {
        let (min_lat, max_lat, min_lng, max_lng) = bounding_box(40.0, -74.0, 10.0);
        assert!(min_lat < 40.0 && max_lat > 40.0);
        assert!(min_lng < -74.0 && max_lng > -74.0);
    }
}

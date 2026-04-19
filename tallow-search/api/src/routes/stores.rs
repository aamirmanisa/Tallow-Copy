use axum::{Router, routing::get, Json, extract::Query};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::state::AppState;

#[derive(Deserialize)]
pub struct NearbyQuery {
    pub zip: String,
    pub radius: Option<f64>,
}

#[derive(Serialize, Clone)]
pub struct Store {
    pub name: String,
    pub address: String,
    pub city: String,
    pub state: String,
    pub zip: String,
    pub lat: f64,
    pub lng: f64,
    pub store_type: String,
    pub distance_miles: Option<f64>,
    pub snap_authorized: bool,
}

#[derive(Serialize)]
pub struct NearbyResponse {
    pub zip: String,
    pub radius_miles: f64,
    pub stores: Vec<Store>,
    pub total: usize,
}

/// Geocode a ZIP code to lat/lng using the US Census geocoder (free, no key).
async fn geocode_zip(client: &reqwest::Client, zip: &str) -> Option<(f64, f64)> {
    let url = format!(
        "https://geocoding.geo.census.gov/geocoder/locations/onelineaddress?address={}&benchmark=Public_AR_Current&format=json",
        zip
    );
    let resp = client.get(&url).send().await.ok()?;
    let body: serde_json::Value = resp.json().await.ok()?;
    let matches = body["result"]["addressMatches"].as_array()?;
    if let Some(first) = matches.first() {
        let lng = first["coordinates"]["x"].as_f64()?;
        let lat = first["coordinates"]["y"].as_f64()?;
        return Some((lat, lng));
    }
    // Fallback: hardcoded common ZIPs for reliability
    match zip {
        "77406" => Some((29.6166, -95.7469)),
        "77407" => Some((29.6530, -95.7281)),
        "77494" => Some((29.7355, -95.8179)),
        "77459" => Some((29.5565, -95.5835)),
        _ => None,
    }
}

/// Haversine distance in miles between two lat/lng points.
fn haversine_miles(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> f64 {
    let r = 3958.8; // Earth radius in miles
    let d_lat = (lat2 - lat1).to_radians();
    let d_lng = (lng2 - lng1).to_radians();
    let a = (d_lat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (d_lng / 2.0).sin().powi(2);
    let c = 2.0 * a.sqrt().asin();
    r * c
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/v1/stores/near", get(nearby_stores))
}

/// GET /api/v1/stores/near?zip=77406&radius=10
///
/// Returns SNAP-authorized grocery stores near a ZIP code using the
/// USDA SNAP Store Locations ArcGIS REST endpoint.
async fn nearby_stores(
    Query(params): Query<NearbyQuery>,
) -> Result<Json<NearbyResponse>, (StatusCode, Json<serde_json::Value>)> {
    let radius = params.radius.unwrap_or(10.0);
    let zip = params.zip.trim().to_string();

    if zip.len() != 5 || !zip.chars().all(|c| c.is_ascii_digit()) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "zip must be a 5-digit US ZIP code"})),
        ));
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap();

    // Try geocoding the ZIP to get lat/lng for radius search
    let coords = geocode_zip(&client, &zip).await;

    let stores = if let Some((lat, lng)) = coords {
        // Radius-based search using geometry
        fetch_stores_by_geometry(&client, lat, lng, radius).await
    } else {
        // Fallback: query by ZIP code directly
        fetch_stores_by_zip(&client, &zip).await
    };

    let stores = match stores {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("USDA SNAP store lookup failed: {}", e);
            return Err((
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({"error": "upstream USDA API unavailable", "detail": e.to_string()})),
            ));
        }
    };

    let total = stores.len();
    Ok(Json(NearbyResponse {
        zip,
        radius_miles: radius,
        stores,
        total,
    }))
}

/// Fetch stores via ArcGIS geometry (point + radius).
async fn fetch_stores_by_geometry(
    client: &reqwest::Client,
    lat: f64,
    lng: f64,
    radius_miles: f64,
) -> anyhow::Result<Vec<Store>> {
    let url = "https://services1.arcgis.com/RLQu0rK7h4kbsBq5/arcgis/rest/services/Store_Locations/FeatureServer/0/query";

    let resp = client
        .get(url)
        .query(&[
            ("geometry", format!("{},{}", lng, lat)),
            ("geometryType", "esriGeometryPoint".to_string()),
            ("distance", radius_miles.to_string()),
            ("units", "esriSRUnit_StatuteMile".to_string()),
            (
                "outFields",
                "Store_Name,Address,City,State,Zip5,Latitude,Longitude,Store_Type".to_string(),
            ),
            ("resultRecordCount", "200".to_string()),
            ("f", "json".to_string()),
        ])
        .send()
        .await?;

    let body: serde_json::Value = resp.json().await?;
    parse_arcgis_features(&body, Some((lat, lng)))
}

/// Fetch stores by ZIP code filter.
async fn fetch_stores_by_zip(
    client: &reqwest::Client,
    zip: &str,
) -> anyhow::Result<Vec<Store>> {
    let url = "https://services1.arcgis.com/RLQu0rK7h4kbsBq5/arcgis/rest/services/Store_Locations/FeatureServer/0/query";

    let resp = client
        .get(url)
        .query(&[
            ("where", format!("Zip5='{}'", zip)),
            (
                "outFields",
                "Store_Name,Address,City,State,Zip5,Latitude,Longitude,Store_Type".to_string(),
            ),
            ("resultRecordCount", "200".to_string()),
            ("f", "json".to_string()),
        ])
        .send()
        .await?;

    let body: serde_json::Value = resp.json().await?;
    parse_arcgis_features(&body, None)
}

/// Parse ArcGIS FeatureServer JSON response into Store structs.
fn parse_arcgis_features(
    body: &serde_json::Value,
    origin: Option<(f64, f64)>,
) -> anyhow::Result<Vec<Store>> {
    let features = body["features"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("no features array in USDA response"))?;

    let mut stores: Vec<Store> = features
        .iter()
        .filter_map(|f| {
            let attrs = &f["attributes"];
            let name = attrs["Store_Name"].as_str().unwrap_or("").to_string();
            let address = attrs["Address"].as_str().unwrap_or("").to_string();
            let city = attrs["City"].as_str().unwrap_or("").to_string();
            let state = attrs["State"].as_str().unwrap_or("").to_string();
            let zip = attrs["Zip5"].as_str().unwrap_or("").to_string();
            let lat = attrs["Latitude"].as_f64().unwrap_or(0.0);
            let lng = attrs["Longitude"].as_f64().unwrap_or(0.0);
            let store_type = attrs["Store_Type"].as_str().unwrap_or("").to_string();

            if name.is_empty() || lat == 0.0 {
                return None;
            }

            let distance_miles = origin.map(|(olat, olng)| {
                (haversine_miles(olat, olng, lat, lng) * 10.0).round() / 10.0
            });

            Some(Store {
                name,
                address,
                city,
                state,
                zip,
                lat,
                lng,
                store_type,
                distance_miles,
                snap_authorized: true, // All results from this API are SNAP-authorized
            })
        })
        .collect();

    // Sort by distance if origin was provided
    if origin.is_some() {
        stores.sort_by(|a, b| {
            a.distance_miles
                .unwrap_or(f64::MAX)
                .partial_cmp(&b.distance_miles.unwrap_or(f64::MAX))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    Ok(stores)
}

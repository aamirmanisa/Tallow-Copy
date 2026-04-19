use axum::{Router, routing::get, Json, extract::Path};
use axum::http::StatusCode;
use serde::Serialize;
use tallow::browser::presets::{PresetManager, ScrapeLevel, LevelConfig};

use crate::state::AppState;

#[derive(Serialize)]
pub struct PresetSummary {
    pub domain: String,
    pub display_name: String,
    pub brand_color: String,
    pub default_level: String,
    pub default_level_rank: u8,
}

#[derive(Serialize)]
pub struct LevelSummary {
    pub rank: u8,
    pub name: &'static str,
    pub description: &'static str,
}

#[derive(Serialize)]
pub struct PresetDetailResponse {
    pub domain: String,
    pub display_name: String,
    pub brand_color: String,
    pub default_level: String,
    pub levels: Vec<PresetLevelDetail>,
}

#[derive(Serialize)]
pub struct PresetLevelDetail {
    pub rank: u8,
    pub name: &'static str,
    pub description: &'static str,
    pub config: LevelConfig,
    pub site_data: Option<SiteLevelSummary>,
}

#[derive(Serialize)]
pub struct SiteLevelSummary {
    pub description: String,
    pub data_fields: Vec<String>,
    pub endpoints: Vec<String>,
    pub requires_auth: bool,
    pub estimated_items: String,
    pub estimated_time: String,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/presets", get(list_presets))
        .route("/presets/levels", get(list_levels))
        .route("/presets/{domain}", get(get_preset))
}

async fn list_presets() -> Json<Vec<PresetSummary>> {
    let mgr = PresetManager::new();
    let presets: Vec<PresetSummary> = mgr.list_sites().iter().map(|sp| {
        PresetSummary {
            domain: sp.domain.clone(),
            display_name: sp.display_name.clone(),
            brand_color: sp.brand_color.clone(),
            default_level: sp.default_level.to_string(),
            default_level_rank: sp.default_level.rank(),
        }
    }).collect();
    Json(presets)
}

async fn list_levels() -> Json<Vec<LevelSummary>> {
    let levels: Vec<LevelSummary> = PresetManager::list_levels()
        .into_iter()
        .map(|(l, name, desc)| LevelSummary { rank: l.rank(), name, description: desc })
        .collect();
    Json(levels)
}

async fn get_preset(
    Path(domain): Path<String>,
) -> Result<Json<PresetDetailResponse>, StatusCode> {
    let mgr = PresetManager::new();
    let preset = mgr.get_site_preset(&domain).ok_or(StatusCode::NOT_FOUND)?;

    let levels: Vec<PresetLevelDetail> = ScrapeLevel::all().iter().map(|&level| {
        let config = mgr.get_level_config(level);
        let site_data = preset.levels.get(&level).map(|sd| SiteLevelSummary {
            description: sd.description.clone(),
            data_fields: sd.data_fields.clone(),
            endpoints: sd.endpoints.clone(),
            requires_auth: sd.requires_auth,
            estimated_items: sd.estimated_items.clone(),
            estimated_time: sd.estimated_time.clone(),
        });
        PresetLevelDetail {
            rank: level.rank(),
            name: level.name(),
            description: level.description(),
            config,
            site_data,
        }
    }).collect();

    Ok(Json(PresetDetailResponse {
        domain: preset.domain.clone(),
        display_name: preset.display_name.clone(),
        brand_color: preset.brand_color.clone(),
        default_level: preset.default_level.to_string(),
        levels,
    }))
}

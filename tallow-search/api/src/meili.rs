use meilisearch_sdk::client::Client;

pub async fn initialize(url: &str, key: &str) -> anyhow::Result<Client> {
    let client = Client::new(url, Some(key))?;

    // Create index (ignore error if already exists)
    client.create_index("scrape_results", Some("id")).await.ok();

    let index = client.index("scrape_results");

    // Searchable: url and extracted text
    index
        .set_searchable_attributes(["url", "extracted_text", "vendor", "title"])
        .await
        .ok();

    // Filterable: vendor, job_id, status
    index
        .set_filterable_attributes(["vendor", "job_id", "status_code"])
        .await
        .ok();

    // Sortable
    index
        .set_sortable_attributes(["created_at", "latency_ms"])
        .await
        .ok();

    // Configure vector embedder for hybrid search (Meilisearch v1.6+)
    // Uses userProvided source with 384 dimensions (fastembed-compatible)
    configure_embedders(url, key).await;

    Ok(client)
}

/// Configure the embedder on the scrape_results index via raw HTTP PATCH.
/// The meilisearch-sdk v0.27 doesn't expose embedder settings, so we call
/// the REST API directly.
async fn configure_embedders(meili_url: &str, meili_key: &str) {
    let url = format!("{}/indexes/scrape_results/settings", meili_url.trim_end_matches('/'));
    let body = serde_json::json!({
        "embedders": {
            "default": {
                "source": "userProvided",
                "dimensions": 384
            }
        }
    });

    let client = reqwest::Client::new();
    let mut req = client.patch(&url).json(&body);
    if !meili_key.is_empty() {
        req = req.header("Authorization", format!("Bearer {}", meili_key));
    }

    match req.send().await {
        Ok(resp) if resp.status().is_success() || resp.status().as_u16() == 202 => {
            tracing::info!("Meilisearch embedder configured (384-dim userProvided)");
        }
        Ok(resp) => {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            tracing::warn!("Meilisearch embedder config returned {status}: {body}");
        }
        Err(e) => {
            tracing::warn!("Failed to configure Meilisearch embedder: {e}");
        }
    }
}

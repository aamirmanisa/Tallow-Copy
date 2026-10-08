use anyhow::Context;
use reqwest::Client;
use serde_json::Value;
use std::path::PathBuf;

/// Discover daemon connection details from config files on disk.
/// Reads `~/.tallow/daemon/port` and `~/.tallow/daemon/token`.
fn discover_daemon() -> Option<(u16, String)> {
    let data_dir = dirs::data_dir()?.join("tallow").join("daemon");
    let port_str = std::fs::read_to_string(data_dir.join("port")).ok()?;
    let port: u16 = port_str.trim().parse().ok()?;
    let token = std::fs::read_to_string(data_dir.join("token")).ok()?;
    Some((port, token.trim().to_string()))
}

/// Create an HTTP client and base URL for talking to the daemon.
/// Returns (client, base_url, token) or None if daemon not running.
fn daemon_client() -> Option<(Client, String, String)> {
    let (port, token) = discover_daemon()?;
    let base_url = format!("http://127.0.0.1:{}", port);
    let client = Client::new();
    Some((client, base_url, token))
}

/// Handle `tallow daemon status` — health check against the daemon.
pub async fn daemon_status() -> anyhow::Result<()> {
    match discover_daemon() {
        Some((port, _token)) => {
            let url = format!("http://127.0.0.1:{}/health", port);
            let resp = reqwest::get(&url).await.context("failed to connect to daemon")?;
            if resp.status().is_success() {
                let body: Value = resp.json().await.unwrap_or_default();
                println!("Daemon: running");
                println!(
                    "  Status:    {}",
                    body["status"].as_str().unwrap_or("unknown")
                );
                println!(
                    "  Uptime:    {:.1}s",
                    body["uptime_secs"].as_f64().unwrap_or(0.0)
                );
                println!(
                    "  Version:   {}",
                    body["version"].as_str().unwrap_or("unknown")
                );
                println!(
                    "  Jobs:      {}",
                    body["active_jobs"].as_u64().unwrap_or(0)
                );
                println!("  Port:      {}", port);
            } else {
                println!("Daemon: error (HTTP {})", resp.status());
            }
        }
        None => {
            println!("Daemon: not running");
            println!("  (No port/token file found in ~/.tallow/daemon/)");
        }
    }
    Ok(())
}

/// Handle `tallow daemon stop` — POST /shutdown.
pub async fn daemon_stop() -> anyhow::Result<()> {
    let (client, base_url, token) = daemon_client()
        .context("Daemon is not running (no port/token found)")?;

    let resp = client
        .post(format!("{}/shutdown", base_url))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .context("failed to connect to daemon")?;

    if resp.status().is_success() {
        let body: Value = resp.json().await.unwrap_or_default();
        println!(
            "Daemon: {}",
            body["status"].as_str().unwrap_or("shutting_down")
        );
    } else {
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Failed to stop daemon: {}", body);
    }
    Ok(())
}

/// Handle `tallow job list [--status <status>]`.
pub async fn job_list(status_filter: Option<String>) -> anyhow::Result<()> {
    let (client, base_url, token) =
        daemon_client().context("Daemon is not running (no port/token found)")?;

    let mut url = format!("{}/jobs", base_url);
    if let Some(ref status) = status_filter {
        url = format!("{}?status={}", url, status);
    }

    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .context("failed to connect to daemon")?;

    let body: Value = resp.json().await.unwrap_or_default();
    let jobs = body["jobs"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);

    if jobs.is_empty() {
        println!("No jobs found.");
    } else {
        println!(
            "{:<36} | {:<12} | {:<20} | {}",
            "ID", "Status", "Name", "Created"
        );
        println!("{}", "-".repeat(90));
        for job in jobs {
            let name = job["name"]
                .as_str()
                .unwrap_or("")
                .chars()
                .take(20)
                .collect::<String>();
            println!(
                "{:<36} | {:<12} | {:<20} | {}",
                job["id"].as_str().unwrap_or(""),
                job["status"].as_str().unwrap_or(""),
                name,
                job["created_at"].as_str().unwrap_or(""),
            );
        }
    }
    Ok(())
}

/// Handle `tallow job submit <script>` — POST /jobs.
pub async fn job_submit(script_path: &str) -> anyhow::Result<()> {
    let (client, base_url, token) =
        daemon_client().context("Daemon is not running (no port/token found)")?;

    // Read the script file
    let script_content =
        std::fs::read_to_string(script_path).context("failed to read script file")?;
    let script_name = PathBuf::from(script_path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "untitled".to_string());

    let body = serde_json::json!({
        "name": script_name,
        "config": {
            "script": script_content,
            "type": "tallow_script"
        }
    });

    let resp = client
        .post(format!("{}/jobs", base_url))
        .header("Authorization", format!("Bearer {}", token))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .context("failed to connect to daemon")?;

    if resp.status().is_success() {
        let job: Value = resp.json().await.unwrap_or_default();
        println!("Job submitted: {}", job["id"].as_str().unwrap_or("unknown"));
        println!(
            "Status: {}",
            job["status"].as_str().unwrap_or("unknown")
        );
    } else {
        let status = resp.status();
        let error = resp.text().await.unwrap_or_default();
        if status == reqwest::StatusCode::UNPROCESSABLE_ENTITY {
            // The daemon rejected the job at submit time (honest contract).
            // Surface its reason verbatim so the user knows the job was never
            // queued.
            anyhow::bail!("Job rejected at submit time (HTTP 422): {}", error.trim());
        }
        anyhow::bail!("Failed to submit job (HTTP {}): {}", status, error.trim());
    }
    Ok(())
}

/// Handle `tallow job show <id>` — GET /jobs/{id}.
pub async fn job_show(id: &str) -> anyhow::Result<()> {
    let (client, base_url, token) =
        daemon_client().context("Daemon is not running (no port/token found)")?;

    let resp = client
        .get(format!("{}/jobs/{}", base_url, id))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .context("failed to connect to daemon")?;

    if resp.status().is_success() {
        let job: Value = resp.json().await.unwrap_or_default();
        println!("Job: {}", id);
        println!("  Name:       {}", job["name"].as_str().unwrap_or(""));
        println!("  Status:     {}", job["status"].as_str().unwrap_or(""));
        println!(
            "  Created:    {}",
            job["created_at"].as_str().unwrap_or("")
        );
        println!(
            "  Updated:    {}",
            job["updated_at"].as_str().unwrap_or("")
        );
        if let Some(err) = job["error_message"].as_str() {
            if !err.is_empty() {
                println!("  Error:      {}", err);
            }
        }
    } else if resp.status() == reqwest::StatusCode::NOT_FOUND {
        anyhow::bail!("Job not found: {}", id);
    } else {
        let error = resp.text().await.unwrap_or_default();
        anyhow::bail!("Failed to get job: {}", error);
    }
    Ok(())
}

/// Handle `tallow job history <id>` — GET /jobs/{id}/history.
pub async fn job_history(id: &str) -> anyhow::Result<()> {
    let (client, base_url, token) =
        daemon_client().context("Daemon is not running (no port/token found)")?;

    let resp = client
        .get(format!("{}/jobs/{}/history", base_url, id))
        .header("Authorization", format!("Bearer {}", token))
        .send()
        .await
        .context("failed to connect to daemon")?;

    if resp.status().is_success() {
        let body: Value = resp.json().await.unwrap_or_default();
        let events = body["events"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
        println!("History for job {}:", id);
        for event in events {
            println!(
                "  {} | {} | {}",
                event["timestamp"].as_str().unwrap_or(""),
                event["event"].as_str().unwrap_or(""),
                event["detail"].as_str().unwrap_or(""),
            );
        }
    } else {
        let error = resp.text().await.unwrap_or_default();
        anyhow::bail!("Failed to get job history: {}", error);
    }
    Ok(())
}

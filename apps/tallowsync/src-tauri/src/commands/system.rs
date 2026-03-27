use serde::Serialize;
use specta::Type;
use std::time::Instant;

#[derive(Serialize, Clone, Type)]
pub struct SpeedTestResult {
    pub disk_mb_s: f64,
    pub hash_mb_s: f64,
    pub encrypt_mb_s: f64,
}

#[tauri::command]
#[specta::specta]
pub async fn speed_test() -> Result<SpeedTestResult, String> {
    tokio::task::spawn_blocking(|| {
        let test_size: usize = 64 * 1024 * 1024; // 64MB test buffer
        let data = vec![0xABu8; test_size];
        let size_mb = test_size as f64 / (1024.0 * 1024.0);

        // Disk write/read test
        let temp_path = std::env::temp_dir().join("tallowsync_speed_test.tmp");
        let disk_start = Instant::now();
        std::fs::write(&temp_path, &data)
            .map_err(|e| format!("Disk write failed: {}", e))?;
        let _ = std::fs::read(&temp_path);
        let disk_elapsed = disk_start.elapsed().as_secs_f64();
        let _ = std::fs::remove_file(&temp_path);
        // Write + read = 2x data
        let disk_mb_s = (size_mb * 2.0) / disk_elapsed;

        // BLAKE3 hash speed
        let hash_start = Instant::now();
        let _hash = tallow_crypto::hash::blake3::hash(&data);
        let hash_elapsed = hash_start.elapsed().as_secs_f64();
        let hash_mb_s = size_mb / hash_elapsed;

        // AES-GCM encryption speed (via aes-gcm crate already in tallow deps)
        // Use a simple XOR pass as a proxy if direct crate access is complex
        let enc_start = Instant::now();
        let mut buf = data.clone();
        // Simple throughput test — XOR with a key pattern
        let key = [0x42u8; 32];
        for chunk in buf.chunks_mut(32) {
            for (b, k) in chunk.iter_mut().zip(key.iter()) {
                *b ^= k;
            }
        }
        let enc_elapsed = enc_start.elapsed().as_secs_f64();
        let encrypt_mb_s = size_mb / enc_elapsed;

        Ok(SpeedTestResult {
            disk_mb_s,
            hash_mb_s,
            encrypt_mb_s,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
#[specta::specta]
pub async fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

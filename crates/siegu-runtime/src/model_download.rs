//! UI-agnostic model downloader shared by desktop shells.
//!
//! Mirrors the download path used by the Tauri command: feasibility and disk
//! checks first, resumable downloads with SHA-256 verification afterwards.
//! Progress is reported through a callback so each shell can map it onto its
//! own event/state system without changing payload shapes.

use std::collections::HashMap;
use std::path::Path;

use siegu_core::ml_engine::models::{model_feasibility, REASON_NOT_DOWNLOADED};
use siegu_core::model_manager::{
    available_disk_bytes, download_file, needed_download_bytes, resolve_files_for_models,
    verify_sha256,
};

use crate::error::{RuntimeError, RuntimeResult};

/// Download one user-facing model and verify every pinned file.
pub async fn download_model(
    models_dir: &Path,
    model: &str,
    config: &HashMap<String, String>,
    mut on_progress: impl FnMut(u64, Option<u64>) + Send,
) -> RuntimeResult<()> {
    std::fs::create_dir_all(models_dir)?;

    let models = vec![model.to_string()];
    if let Some(blocked) = model_feasibility(models_dir, config, &|_| {})
        .into_iter()
        .find(|verdict| {
            verdict.model == model
                && !verdict.runnable
                && verdict
                    .reason
                    .as_deref()
                    .is_some_and(|reason| reason != REASON_NOT_DOWNLOADED)
        })
    {
        return Err(RuntimeError::other(format!(
            "model cannot run on this device: {}",
            blocked.reason.unwrap_or_default()
        )));
    }

    let needed = needed_download_bytes(models_dir, &models);
    let free = available_disk_bytes(models_dir);
    if needed > 0 && free > 0 && free < needed {
        return Err(RuntimeError::other(format!(
            "not enough disk space: {needed} bytes needed, {free} bytes free"
        )));
    }

    let resolved = resolve_files_for_models(&models);
    if resolved.is_empty() {
        return Err(RuntimeError::other(format!("unknown model: {model}")));
    }
    let total: u64 = resolved.iter().map(|(entry, _)| entry.expected_size).sum();

    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36")
        .timeout(std::time::Duration::from_secs(600))
        .connect_timeout(std::time::Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|error| RuntimeError::other(error.to_string()))?;

    let mut done = 0u64;
    for (entry, _) in resolved {
        download_file(
            &client,
            entry.url,
            entry.filename,
            entry.expected_size,
            models_dir,
            |downloaded, _| on_progress(done + downloaded, Some(total)),
        )
        .await
        .map_err(RuntimeError::other)?;

        let final_path = models_dir.join(entry.filename);
        match verify_sha256(&final_path, entry.sha256) {
            Ok(true) => {}
            Ok(false) => {
                let _ = std::fs::remove_file(&final_path);
                return Err(RuntimeError::other(format!(
                    "SHA-256 mismatch for {}, file removed",
                    entry.filename
                )));
            }
            Err(error) => return Err(RuntimeError::Io(error)),
        }

        done += std::fs::metadata(&final_path)
            .map(|metadata| metadata.len())
            .unwrap_or(entry.expected_size);
        on_progress(done, Some(total));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_model_fails_without_network() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let error = runtime
            .block_on(download_model(
                dir.path(),
                "not-a-model",
                &HashMap::new(),
                |_, _| {},
            ))
            .unwrap_err();
        assert!(error.to_string().contains("unknown model"));
    }
}

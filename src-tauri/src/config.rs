use crate::models::AppConfig;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static SAVE_SEQ: AtomicU64 = AtomicU64::new(0);

pub fn default_app_data_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("pet-for-vibecoder-sanity")
}

pub fn config_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join("config.json")
}

pub fn load_config(data_dir: &Path) -> AppConfig {
    let path = config_file_path(data_dir);
    if !path.exists() {
        return AppConfig::default();
    }
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
        Err(_) => AppConfig::default(),
    }
}

pub fn save_config(data_dir: &Path, config: &AppConfig) -> Result<(), String> {
    fs::create_dir_all(data_dir).map_err(|e| format!("Failed creating config dir: {e}"))?;
    let path = config_file_path(data_dir);
    let seq = SAVE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = data_dir.join(format!("config.{}.{}.tmp", std::process::id(), seq));
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed serializing config: {e}"))?;
    fs::write(&tmp_path, json).map_err(|e| format!("Failed writing temp config: {e}"))?;
    if let Err(e) = fs::rename(&tmp_path, &path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed finalizing config: {e}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn loads_default_when_missing_and_persists_roundtrip() {
        let dir = tempdir().unwrap();
        let cfg = load_config(dir.path());
        assert!(!cfg.onboarding_completed);
        assert_eq!(cfg.webhook.port, 47890);

        let mut updated = cfg.clone();
        updated.onboarding_completed = true;
        updated.pet_scale = 2.5;
        save_config(dir.path(), &updated).unwrap();

        let reloaded = load_config(dir.path());
        assert!(reloaded.onboarding_completed);
        assert_eq!(reloaded.pet_scale, 2.5);
    }
}

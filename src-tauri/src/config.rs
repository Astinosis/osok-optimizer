use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    pub virustotal_api_key: Option<String>,
    pub last_hardening_scan: Option<String>,
    pub last_threat_scan: Option<String>,
}

fn config_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("osok-sentinel")
}

fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    if !path.exists() {
        return AppConfig::default();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config dir: {}", e))?;
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {}", e))?;
    fs::write(config_path(), json).map_err(|e| format!("Failed to write config: {}", e))?;
    Ok(())
}

pub fn set_virustotal_key(key: String) -> Result<(), String> {
    let mut cfg = load_config();
    cfg.virustotal_api_key = Some(key);
    save_config(&cfg)
}

pub fn get_virustotal_key() -> Option<String> {
    load_config().virustotal_api_key
}

pub fn has_virustotal_key() -> bool {
    get_virustotal_key()
        .map(|k| !k.trim().is_empty())
        .unwrap_or(false)
}

use crate::security::app_data_dir;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

fn default_auto_gaming_exes() -> Vec<String> {
    vec![
        "cs2.exe",
        "VALORANT-Win64-Shipping.exe",
        "FortniteClient-Win64-Shipping.exe",
        "GTA5.exe",
        "r5apex.exe",
        "League of Legends.exe",
        "Overwatch.exe",
        "cod.exe",
        "Cyberpunk2077.exe",
        "eldenring.exe",
        "RocketLeague.exe",
        "dota2.exe",
        "helldivers2.exe",
        "RustClient.exe",
        "Minecraft.Windows.exe",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

fn default_true() -> bool {
    true
}

fn default_cpu_warn() -> f64 {
    80.0
}
fn default_cpu_crit() -> f64 {
    92.0
}
fn default_gpu_warn() -> f64 {
    78.0
}
fn default_gpu_crit() -> f64 {
    88.0
}
fn default_ssd_warn() -> f64 {
    58.0
}
fn default_ssd_crit() -> f64 {
    70.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default)]
    pub minimize_to_tray_on_close: bool,
    #[serde(default = "default_true")]
    pub background_thermal_alerts: bool,
    #[serde(default = "default_cpu_warn")]
    pub cpu_warn_c: f64,
    #[serde(default = "default_cpu_crit")]
    pub cpu_crit_c: f64,
    #[serde(default = "default_gpu_warn")]
    pub gpu_warn_c: f64,
    #[serde(default = "default_gpu_crit")]
    pub gpu_crit_c: f64,
    #[serde(default = "default_ssd_warn")]
    pub ssd_warn_c: f64,
    #[serde(default = "default_ssd_crit")]
    pub ssd_crit_c: f64,
    #[serde(default)]
    pub auto_gaming_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_gaming_pause_wsearch: bool,
    #[serde(default = "default_auto_gaming_exes")]
    pub auto_gaming_exes: Vec<String>,
    #[serde(default)]
    pub privacy_mode: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            minimize_to_tray_on_close: false,
            background_thermal_alerts: true,
            cpu_warn_c: default_cpu_warn(),
            cpu_crit_c: default_cpu_crit(),
            gpu_warn_c: default_gpu_warn(),
            gpu_crit_c: default_gpu_crit(),
            ssd_warn_c: default_ssd_warn(),
            ssd_crit_c: default_ssd_crit(),
            auto_gaming_enabled: false,
            auto_gaming_pause_wsearch: true,
            auto_gaming_exes: default_auto_gaming_exes(),
            privacy_mode: false,
        }
    }
}

pub fn settings_file_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

pub fn load_settings_from(path: &Path) -> AppSettings {
    let Ok(raw) = fs::read_to_string(path) else {
        return AppSettings::default();
    };
    serde_json::from_str::<AppSettings>(&raw).unwrap_or_default()
}

pub fn save_settings_to(path: &Path, settings: &AppSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear directorio de configuración: {}", e))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Error serializando configuración: {}", e))?;
    fs::write(path, json).map_err(|e| format!("No se pudo guardar settings.json: {}", e))
}

pub fn load_settings() -> AppSettings {
    load_settings_from(&settings_file_path())
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    let mut normalized = settings.clone();
    normalized.cpu_warn_c = normalized.cpu_warn_c.clamp(40.0, 105.0);
    normalized.cpu_crit_c = normalized.cpu_crit_c.clamp(normalized.cpu_warn_c + 2.0, 115.0);
    normalized.gpu_warn_c = normalized.gpu_warn_c.clamp(40.0, 105.0);
    normalized.gpu_crit_c = normalized.gpu_crit_c.clamp(normalized.gpu_warn_c + 2.0, 115.0);
    normalized.ssd_warn_c = normalized.ssd_warn_c.clamp(35.0, 95.0);
    normalized.ssd_crit_c = normalized.ssd_crit_c.clamp(normalized.ssd_warn_c + 2.0, 105.0);
    normalized.auto_gaming_exes = normalized
        .auto_gaming_exes
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 128)
        .collect();
    save_settings_to(&settings_file_path(), &normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_defaults_and_partial_json_compat() {
        let def = AppSettings::default();
        assert!(!def.minimize_to_tray_on_close);
        assert!(def.background_thermal_alerts);
        assert!(def.auto_gaming_exes.iter().any(|x| x == "cs2.exe"));

        let partial = r#"{"privacyMode": true, "gpuCritC": 91}"#;
        let parsed: AppSettings = serde_json::from_str(partial).unwrap();
        assert!(parsed.privacy_mode);
        assert_eq!(parsed.gpu_crit_c, 91.0);
        assert_eq!(parsed.cpu_warn_c, 80.0);
        assert!(parsed.background_thermal_alerts);
    }

    #[test]
    fn settings_roundtrip_temp_file() {
        let tmp = std::env::temp_dir().join("tunigpulse_test_settings.json");
        let _ = fs::remove_file(&tmp);

        let cfg = AppSettings {
            minimize_to_tray_on_close: true,
            auto_gaming_enabled: true,
            ..Default::default()
        };
        save_settings_to(&tmp, &cfg).unwrap();

        let loaded = load_settings_from(&tmp);
        assert!(loaded.minimize_to_tray_on_close);
        assert!(loaded.auto_gaming_enabled);
        let _ = fs::remove_file(&tmp);
    }
}

use crate::models::{AuditFinding, AuditSeverity, BaselineSnapshot, SystemProfile};
use crate::powershell::{run_powershell, run_powershell_with_timeout};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WRITE};
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryBackupItem {
    pub hive: String,
    pub subkey: String,
    pub value_name: String,
    pub value_kind: String,
    pub previous_dword: Option<u32>,
    pub previous_string: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RollbackActionKind {
    RegistryBatch {
        items: Vec<RegistryBackupItem>,
    },
    PowerPlan {
        previous_guid: String,
        previous_name: String,
    },
    PowerSubSetting {
        scheme_guid: String,
        subgroup_guid: String,
        setting_guid: String,
        previous_ac_value: u32,
    },
    Hibernation {
        was_enabled: bool,
    },
    DnsConfig {
        interface_index: u32,
        interface_alias: String,
        previous_dns_servers: Vec<String>,
    },
    RemovedAppx {
        package_name: String,
        winget_id: Option<String>,
    },
    NicAdvancedProperty {
        interface_alias: String,
        registry_keyword: String,
        previous_registry_value: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollbackEntry {
    pub id: String,
    pub tweak_id: String,
    pub tweak_name: String,
    pub category: String,
    pub applied_at: String,
    pub summary: String,
    pub action: RollbackActionKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePointInfo {
    pub sequence_number: u32,
    pub description: String,
    pub creation_time: String,
    pub restore_point_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityCenterState {
    pub journal_path: String,
    pub entries: Vec<RollbackEntry>,
    pub restore_points: Vec<RestorePointInfo>,
    pub recovered_boost_notice: Option<String>,
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let dir = base.join("TunigPulse");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn journal_file_path() -> PathBuf {
    app_data_dir().join("journal.json")
}

pub fn load_journal_from(path: &Path) -> Vec<RollbackEntry> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<RollbackEntry>>(&raw).unwrap_or_default()
}

pub fn save_journal_to(path: &Path, entries: &[RollbackEntry]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear directorio de backup: {}", e))?;
    }
    let json = serde_json::to_string_pretty(entries)
        .map_err(|e| format!("Error serializando journal: {}", e))?;
    fs::write(path, json).map_err(|e| format!("No se pudo escribir journal.json: {}", e))
}

pub fn load_journal() -> Vec<RollbackEntry> {
    load_journal_from(&journal_file_path())
}

pub fn has_rollback_entry(tweak_id: &str) -> bool {
    load_journal().iter().any(|e| e.tweak_id == tweak_id)
}

pub fn record_rollback_if_absent(entry: RollbackEntry) -> Result<(), String> {
    let path = journal_file_path();
    let mut entries = load_journal_from(&path);
    if entries.iter().any(|e| e.tweak_id == entry.tweak_id) {
        return Ok(());
    }
    entries.push(entry);
    save_journal_to(&path, &entries)
}

pub fn remove_rollback_from(path: &Path, tweak_id: &str) -> Option<RollbackEntry> {
    let mut entries = load_journal_from(path);
    let idx = entries.iter().position(|e| e.tweak_id == tweak_id)?;
    let removed = entries.remove(idx);
    let _ = save_journal_to(path, &entries);
    Some(removed)
}

fn root_hive(hive: &str) -> Result<winreg::HKEY, String> {
    match hive {
        "HKCU" => Ok(HKEY_CURRENT_USER),
        "HKLM" => Ok(HKEY_LOCAL_MACHINE),
        _ => Err(format!("Hive desconocido: {}", hive)),
    }
}

fn apply_registry_backup_item(item: &RegistryBackupItem) -> Result<(), String> {
    let root = RegKey::predef(root_hive(&item.hive)?);
    if item.value_kind == "dword" {
        match item.previous_dword {
            Some(val) => {
                let (key, _) = root
                    .create_subkey(&item.subkey)
                    .map_err(|e| format!("Error abriendo {}: {}", item.subkey, e))?;
                key.set_value(&item.value_name, &val)
                    .map_err(|e| format!("Error restaurando {}: {}", item.value_name, e))?;
            }
            None => {
                if let Ok(key) = root.open_subkey_with_flags(&item.subkey, KEY_WRITE) {
                    let _ = key.delete_value(&item.value_name);
                }
            }
        }
    } else if item.value_kind == "string" {
        match &item.previous_string {
            Some(val) => {
                let (key, _) = root
                    .create_subkey(&item.subkey)
                    .map_err(|e| format!("Error abriendo {}: {}", item.subkey, e))?;
                key.set_value(&item.value_name, val)
                    .map_err(|e| format!("Error restaurando {}: {}", item.value_name, e))?;
            }
            None => {
                if let Ok(key) = root.open_subkey_with_flags(&item.subkey, KEY_WRITE) {
                    let _ = key.delete_value(&item.value_name);
                }
            }
        }
    }
    Ok(())
}

fn execute_rollback_action(entry: &RollbackEntry) -> Result<(), String> {
    match &entry.action {
        RollbackActionKind::RegistryBatch { items } => {
            for item in items {
                if let Err(err) = apply_registry_backup_item(item) {
                    // Legacy rollback entries may contain UCPD-protected TaskbarDa; don't abort restoring sibling keys.
                    if item.value_name != "TaskbarDa" {
                        return Err(err);
                    }
                }
            }
            if entry.tweak_id == "mouse_accel_off" {
                let _ = run_powershell(
                    r#"Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class MouseSpi { [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint uiAction, uint uiParam, int[] pvParam, uint fWinIni); }' -ErrorAction SilentlyContinue; $p = [int[]](0,0,0); [MouseSpi]::SystemParametersInfo(4, 0, $p, 3) | Out-Null"#,
                );
            }
        }
        RollbackActionKind::PowerPlan { previous_guid, .. } => {
            let out = Command::new("powercfg")
                .args(["/setactive", previous_guid])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Error ejecutando powercfg: {}", e))?;
            if !out.status.success() {
                return Err(format!(
                    "No se pudo restaurar el plan de energía {}",
                    previous_guid
                ));
            }
        }
        RollbackActionKind::PowerSubSetting {
            scheme_guid,
            subgroup_guid,
            setting_guid,
            previous_ac_value,
        } => {
            let val_str = previous_ac_value.to_string();
            let out = Command::new("powercfg")
                .args([
                    "/setacvalueindex",
                    scheme_guid,
                    subgroup_guid,
                    setting_guid,
                    &val_str,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Error ejecutando powercfg: {}", e))?;
            if !out.status.success() {
                return Err("No se pudo restaurar el ajuste de energía".to_string());
            }
            let _ = Command::new("powercfg")
                .args(["/setactive", scheme_guid])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        RollbackActionKind::Hibernation { was_enabled } => {
            let arg = if *was_enabled { "on" } else { "off" };
            let out = Command::new("powercfg")
                .args(["/h", arg])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Error ejecutando powercfg /h: {}", e))?;
            if !out.status.success() {
                return Err(format!("No se pudo restaurar hibernación ({})", arg));
            }
        }
        RollbackActionKind::DnsConfig {
            interface_index,
            previous_dns_servers,
            ..
        } => {
            let script = if previous_dns_servers.is_empty() {
                format!(
                    "Set-DnsClientServerAddress -InterfaceIndex {} -ResetServerAddresses -ErrorAction Stop",
                    interface_index
                )
            } else {
                let joined = previous_dns_servers
                    .iter()
                    .map(|s| format!("'{}'", s.replace('\'', "")))
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "Set-DnsClientServerAddress -InterfaceIndex {} -ServerAddresses @({}) -ErrorAction Stop",
                    interface_index, joined
                )
            };
            run_powershell(&script)?;
            let _ = Command::new("ipconfig")
                .arg("/flushdns")
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        RollbackActionKind::RemovedAppx {
            package_name,
            winget_id,
        } => {
            if let Some(id) = winget_id {
                let out = Command::new("winget")
                    .args([
                        "install",
                        "--id",
                        id,
                        "--source",
                        "msstore",
                        "--accept-package-agreements",
                        "--accept-source-agreements",
                        "--silent",
                    ])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                    .map_err(|e| format!("No se pudo ejecutar winget: {}", e))?;
                if !out.status.success() {
                    return Err(format!(
                        "No se pudo reinstalar '{}' automáticamente desde Microsoft Store (código {:?}). Podés buscarla en Microsoft Store.",
                        package_name,
                        out.status.code()
                    ));
                }
            } else {
                return Err(format!(
                    "La app '{}' no tiene ID automático de Store en winget; podés reinstalarla desde Microsoft Store.",
                    package_name
                ));
            }
        }
        RollbackActionKind::NicAdvancedProperty {
            interface_alias,
            registry_keyword,
            previous_registry_value,
        } => {
            let alias = interface_alias.replace('\'', "''");
            let kw = registry_keyword.replace('\'', "''");
            let val = previous_registry_value.replace('\'', "''");
            let script = format!(
                "Set-NetAdapterAdvancedProperty -Name '{}' -RegistryKeyword '{}' -RegistryValue '{}' -ErrorAction Stop",
                alias, kw, val
            );
            run_powershell(&script)?;
        }
    }
    Ok(())
}

pub fn revert_rollback_entry(tweak_id: &str) -> Result<String, String> {
    let path = journal_file_path();
    let entries = load_journal_from(&path);
    let entry = entries
        .iter()
        .find(|e| e.tweak_id == tweak_id)
        .cloned()
        .ok_or_else(|| format!("No hay snapshot guardado para '{}'", tweak_id))?;

    execute_rollback_action(&entry)?;
    remove_rollback_from(&path, tweak_id);
    Ok(format!("Se restauró el valor original de '{}'.", entry.tweak_name))
}

pub fn revert_all_rollbacks() -> Result<usize, String> {
    let path = journal_file_path();
    let mut entries = load_journal_from(&path);
    entries.reverse();
    let mut reverted = 0usize;
    let mut remaining = Vec::new();

    for entry in entries {
        match execute_rollback_action(&entry) {
            Ok(_) => reverted += 1,
            Err(_) => remaining.push(entry),
        }
    }
    remaining.reverse();
    save_journal_to(&path, &remaining)?;
    Ok(reverted)
}

pub fn list_restore_points() -> Vec<RestorePointInfo> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct PsRp {
        sequence_number: Option<u32>,
        description: Option<String>,
        creation_time: Option<String>,
        restore_point_type: Option<u32>,
    }

    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$rps = @(Get-ComputerRestorePoint | Select-Object -Last 10 | ForEach-Object {
    $dt = ""
    try { $dt = ([Management.ManagementDateTimeConverter]::ToDateTime($_.CreationTime)).ToString("yyyy-MM-dd HH:mm") } catch { $dt = "$($_.CreationTime)" }
    [PSCustomObject]@{
        sequenceNumber = [uint32]$_.SequenceNumber
        description = "$($_.Description)"
        creationTime = $dt
        restorePointType = [uint32]$_.RestorePointType
    }
})
$rps | ConvertTo-Json -Compress
"#;

    let Ok(raw) = run_powershell(script) else {
        return Vec::new();
    };
    if raw.is_empty() || raw == "null" {
        return Vec::new();
    }
    let parsed: Vec<PsRp> = if raw.starts_with('[') {
        serde_json::from_str(&raw).unwrap_or_default()
    } else if let Ok(single) = serde_json::from_str::<PsRp>(&raw) {
        vec![single]
    } else {
        Vec::new()
    };

    parsed
        .into_iter()
        .rev()
        .map(|r| {
            let rp_type = match r.restore_point_type.unwrap_or(0) {
                0 => "Instalación de App",
                10 => "Driver / Dispositivo",
                12 => "Modificación de Sistema",
                _ => "Sistema",
            }
            .to_string();
            RestorePointInfo {
                sequence_number: r.sequence_number.unwrap_or(0),
                description: r.description.unwrap_or_else(|| "Punto de restauración".to_string()),
                creation_time: r.creation_time.unwrap_or_default(),
                restore_point_type: rp_type,
            }
        })
        .collect()
}

pub fn create_restore_point(description: &str) -> Result<String, String> {
    let clean_desc = if description.trim().is_empty() {
        format!("TunigPulse Backup {}", Local::now().format("%Y-%m-%d %H:%M"))
    } else {
        description.trim().replace('\'', "")
    };

    let script = format!(
        "Checkpoint-Computer -Description '{}' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop",
        clean_desc
    );

    match run_powershell_with_timeout(&script, std::time::Duration::from_secs(120)) {
        Ok(_) => Ok(format!("Punto de restauración '{}' creado.", clean_desc)),
        Err(err) => {
            if err.contains("1440") || err.to_lowercase().contains("frequency") {
                Err("Windows limita la creación automática a 1 punto cada 24 horas (ya existe uno reciente).".to_string())
            } else {
                Err(format!(
                    "No se pudo crear el punto de restauración (verificá que Protección del Sistema esté activada en C:): {}",
                    err
                ))
            }
        }
    }
}

pub fn get_security_center_state(recovered_boost_notice: Option<String>) -> SecurityCenterState {
    SecurityCenterState {
        journal_path: journal_file_path().to_string_lossy().to_string(),
        entries: load_journal(),
        restore_points: list_restore_points(),
        recovered_boost_notice,
    }
}

pub fn baseline_file_path() -> PathBuf {
    app_data_dir().join("baseline.json")
}

pub fn load_baseline_from(path: &Path) -> Option<BaselineSnapshot> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<BaselineSnapshot>(&raw).ok()
}

pub fn save_baseline_to(path: &Path, snap: &BaselineSnapshot) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("No se pudo crear directorio para baseline: {}", e))?;
    }
    let json = serde_json::to_string_pretty(snap)
        .map_err(|e| format!("Error serializando baseline: {}", e))?;
    fs::write(path, json).map_err(|e| format!("No se pudo guardar baseline.json: {}", e))
}

pub fn ensure_or_load_baseline(
    profile: &SystemProfile,
    findings: &[AuditFinding],
    health_score: u8,
) -> Option<BaselineSnapshot> {
    let path = baseline_file_path();
    if let Some(existing) = load_baseline_from(&path) {
        return Some(existing);
    }

    let c_free_gb = profile
        .disks
        .iter()
        .find(|d| d.mount_points.iter().any(|m| m.to_uppercase().starts_with("C:")))
        .map(|d| d.free_gb)
        .unwrap_or(0.0);

    let critical_count = findings
        .iter()
        .filter(|f| f.severity == AuditSeverity::Critical)
        .count();
    let warning_count = findings
        .iter()
        .filter(|f| f.severity == AuditSeverity::Warning)
        .count();

    let snap = BaselineSnapshot {
        captured_at: profile.scanned_at.clone(),
        initial_health_score: health_score,
        initial_c_free_gb: c_free_gb,
        initial_startup_count: profile.power_and_gaming.startup_app_count,
        initial_critical_count: critical_count,
        initial_warning_count: warning_count,
    };
    let _ = save_baseline_to(&path, &snap);
    Some(snap)
}

pub fn reset_baseline() -> Result<(), String> {
    let path = baseline_file_path();
    if path.exists() {
        fs::remove_file(&path)
            .map_err(|e| format!("No se pudo reiniciar baseline.json: {}", e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_snapshot_save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("tunigpulse_base_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let bpath = dir.join("baseline.json");

        let snap = BaselineSnapshot {
            captured_at: "2026-11-30 13:00:00".to_string(),
            initial_health_score: 68,
            initial_c_free_gb: 42.5,
            initial_startup_count: 11,
            initial_critical_count: 1,
            initial_warning_count: 3,
        };
        save_baseline_to(&bpath, &snap).unwrap();
        let loaded = load_baseline_from(&bpath).unwrap();
        assert_eq!(loaded.initial_health_score, 68);
        assert_eq!(loaded.initial_startup_count, 11);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn journal_save_load_and_remove_roundtrip() {
        let dir = std::env::temp_dir().join(format!("tunigpulse_journal_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let jpath = dir.join("journal.json");

        let entry = RollbackEntry {
            id: "1".to_string(),
            tweak_id: "game_dvr_off".to_string(),
            tweak_name: "Desactivar GameDVR".to_string(),
            category: "Gaming".to_string(),
            applied_at: "2026-11-30 12:30:00".to_string(),
            summary: "GameDVR_Enabled = 1".to_string(),
            action: RollbackActionKind::RegistryBatch {
                items: vec![RegistryBackupItem {
                    hive: "HKCU".to_string(),
                    subkey: r"System\GameConfigStore".to_string(),
                    value_name: "GameDVR_Enabled".to_string(),
                    value_kind: "dword".to_string(),
                    previous_dword: Some(1),
                    previous_string: None,
                }],
            },
        };

        save_journal_to(&jpath, &[entry]).unwrap();
        let loaded = load_journal_from(&jpath);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].tweak_id, "game_dvr_off");

        let removed = remove_rollback_from(&jpath, "game_dvr_off");
        assert!(removed.is_some());
        assert!(load_journal_from(&jpath).is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}

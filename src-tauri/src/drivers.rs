use crate::maintenance::is_running_as_admin;
use crate::powershell::{run_powershell, run_powershell_with_timeout};
use crate::security::app_data_dir;
use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DriverStatus {
    Optimal,
    Aging,
    Outdated,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledDriverEntry {
    pub device_name: String,
    pub category: String,
    pub provider: String,
    pub version: String,
    pub driver_date: String,
    pub age_months: Option<i64>,
    pub status: DriverStatus,
    pub status_note: String,
    pub vendor_url: Option<String>,
    pub vendor_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverAuditSummary {
    pub scanned_at: String,
    pub total_scanned: usize,
    pub outdated_count: usize,
    pub aging_count: usize,
    pub drivers: Vec<InstalledDriverEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsUpdateDriverItem {
    pub title: String,
    pub driver_model: String,
    pub driver_class: String,
    pub driver_ver_date: String,
    pub size_mb: f64,
    pub is_mandatory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriverBackupResult {
    pub backup_dir: String,
    pub exported_count: usize,
    pub message: String,
}

pub fn is_windows_inbox_driver(provider: &str, version: &str, driver_date: &str) -> bool {
    let trimmed_date = driver_date.trim();
    if trimmed_date.starts_with("2006-") {
        return true;
    }
    provider.to_lowercase().contains("microsoft") && version.trim().starts_with("10.0.")
}

pub fn is_symbolic_vendor_date(driver_date: &str) -> bool {
    let year_opt = driver_date
        .trim()
        .split('-')
        .next()
        .and_then(|y| y.parse::<i32>().ok());
    matches!(year_opt, Some(y) if (1960..=2006).contains(&y))
}

pub fn is_ignored_virtual_driver(device_name: &str, device_class: &str) -> bool {
    let lower_name = device_name.to_lowercase();
    let blocked_needles = [
        "wan miniport",
        "microsoft wi-fi direct",
        "kernel debug",
        "composite bus",
        "root enumerator",
        "hyper-v",
        "teredo",
        "isatap",
        "6to4",
        "kdnic",
        "loopback",
        "virtual adapter",
        "redirector",
        "basic display",
        "basic render",
    ];
    if blocked_needles.iter().any(|n| lower_name.contains(n)) {
        return true;
    }

    if device_class.eq_ignore_ascii_case("MEDIA") {
        let virtual_audio_needles = [
            "fxsound",
            "virtual audio",
            "vb-audio",
            "voicemeeter",
            "steam streaming",
            "oculus virtual",
            "sonar",
        ];
        if virtual_audio_needles.iter().any(|n| lower_name.contains(n)) {
            return true;
        }
    }

    if device_class.eq_ignore_ascii_case("System") {
        let chipset_keywords = [
            "chipset",
            "smbus",
            "management engine",
            "pci express",
            "pci-to-pci",
            "amd psp",
            "amd gpio",
            "amd smb",
            "intel(r) ",
            "lpc",
            "serial io",
            "spi",
            "thermal subsystem",
            "gna",
            "platform device",
        ];
        return !chipset_keywords.iter().any(|k| lower_name.contains(k));
    }

    false
}

pub fn map_driver_category(device_class: &str) -> &'static str {
    match device_class.trim().to_uppercase().as_str() {
        "DISPLAY" => "GPU",
        "NET" => "Red (Ethernet/Wi-Fi)",
        "MEDIA" => "Audio",
        "SYSTEM" => "Chipset / PCI",
        "SCSIADAPTER" | "HDC" => "Almacenamiento",
        "BLUETOOTH" => "Bluetooth",
        _ => "Sistema",
    }
}

pub fn classify_driver_age(category: &str, age_months: Option<i64>) -> (DriverStatus, String) {
    let Some(months) = age_months else {
        return (
            DriverStatus::Unknown,
            "Fecha no informada por el controlador.".to_string(),
        );
    };

    if category == "GPU" {
        if months > 14 {
            return (
                DriverStatus::Outdated,
                format!(
                    "Driver gráfico con {} meses de antigüedad: conviene actualizar desde el sitio oficial.",
                    months
                ),
            );
        }
        if months > 8 {
            return (
                DriverStatus::Aging,
                format!(
                    "Tiene {} meses; revisá si hay nueva versión oficial para juegos recientes.",
                    months
                ),
            );
        }
        return (
            DriverStatus::Optimal,
            format!("Controlador gráfico reciente ({} meses).", months),
        );
    }

    if category == "Red (Ethernet/Wi-Fi)" || category == "Audio" {
        if months > 24 {
            return (
                DriverStatus::Outdated,
                format!(
                    "Controlador con {} meses: revisar actualizaciones oficiales o en Windows Update.",
                    months
                ),
            );
        }
        if months > 14 {
            return (
                DriverStatus::Aging,
                format!(
                    "{} meses de antigüedad; si funciona estable no es urgente, pero podés chequear updates.",
                    months
                ),
            );
        }
        return (
            DriverStatus::Optimal,
            format!("Al día ({} meses).", months),
        );
    }

    if months > 36 {
        return (
            DriverStatus::Aging,
            format!(
                "{} meses de antigüedad (en chipset/almacenamiento es normal si no hay errores).",
                months
            ),
        );
    }

    (
        DriverStatus::Optimal,
        format!("Al día ({} meses).", months),
    )
}

pub fn match_vendor_download_url(
    device_name: &str,
    provider: &str,
) -> Option<(&'static str, &'static str)> {
    let combined = format!("{} {}", device_name, provider).to_lowercase();
    if combined.contains("nvidia") || combined.contains("geforce") {
        Some((
            "https://www.nvidia.com/en-us/geforce/drivers/",
            "NVIDIA GeForce",
        ))
    } else if combined.contains("amd") || combined.contains("radeon") || combined.contains("advanced micro") {
        Some((
            "https://www.amd.com/en/support/download/drivers.html",
            "AMD Adrenalin / Chipset",
        ))
    } else if combined.contains("intel") {
        Some((
            "https://www.intel.com/content/www/us/en/download-center/home.html",
            "Intel Drivers",
        ))
    } else if combined.contains("realtek") {
        Some((
            "https://www.realtek.com/Download/List?cate_id=584",
            "Realtek Oficial",
        ))
    } else {
        None
    }
}

fn compute_age_months(date_str: &str, today: NaiveDate) -> Option<i64> {
    let parsed = NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d").ok()?;
    let days = (today - parsed).num_days();
    if days < 0 {
        Some(0)
    } else {
        Some(days / 30)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsDriverRow {
    device_name: Option<String>,
    device_class: Option<String>,
    provider_name: Option<String>,
    driver_version: Option<String>,
    driver_date: Option<String>,
}

pub fn scan_installed_key_drivers() -> Result<DriverAuditSummary, String> {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$classes = @('Display','Net','MEDIA','System','SCSIAdapter','HDC','Bluetooth')
$list = @(Get-CimInstance Win32_PnPSignedDriver | Where-Object {
    $_.DeviceName -and ($classes -contains $_.DeviceClass)
} | ForEach-Object {
    $dtStr = ''
    if ($_.DriverDate) {
        try { $dtStr = ([datetime]$_.DriverDate).ToString('yyyy-MM-dd') } catch { $dtStr = '' }
    }
    [PSCustomObject]@{
        deviceName = "$($_.DeviceName)".Trim()
        deviceClass = "$($_.DeviceClass)".Trim()
        providerName = "$($_.DriverProviderName)".Trim()
        driverVersion = "$($_.DriverVersion)".Trim()
        driverDate = $dtStr
    }
})
$list | ConvertTo-Json -Depth 3 -Compress
"#;

    let raw = run_powershell(script)?;
    let rows: Vec<PsDriverRow> = if raw.trim().is_empty() || raw.trim() == "null" {
        Vec::new()
    } else if raw.starts_with('[') {
        serde_json::from_str(&raw).map_err(|e| format!("Error leyendo drivers WMI: {}", e))?
    } else {
        vec![serde_json::from_str(&raw).map_err(|e| format!("Error leyendo driver WMI: {}", e))?]
    };

    let today = Local::now().date_naive();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut entries = Vec::new();

    for row in rows {
        let device_name = row.device_name.unwrap_or_default();
        if device_name.is_empty() {
            continue;
        }
        let device_class = row.device_class.unwrap_or_default();
        let provider = row.provider_name.unwrap_or_else(|| "Desconocido".to_string());
        let version = row.driver_version.unwrap_or_else(|| "N/D".to_string());
        let driver_date = row.driver_date.unwrap_or_default();

        if is_windows_inbox_driver(&provider, &version, &driver_date) {
            continue;
        }
        if is_ignored_virtual_driver(&device_name, &device_class) {
            continue;
        }

        let category = map_driver_category(&device_class).to_string();
        let dedup_key = if category == "Chipset / PCI" {
            (format!("chipset:{}", provider.to_lowercase()), version.clone())
        } else {
            (device_name.to_lowercase(), version.clone())
        };
        if !seen.insert(dedup_key) {
            continue;
        }

        let display_name = if category == "Chipset / PCI" && provider.to_lowercase().contains("intel") && is_symbolic_vendor_date(&driver_date) {
            "Chipset & Controladores PCI Intel (INF)".to_string()
        } else {
            device_name.clone()
        };

        let display_version = if category == "GPU" {
            let short = crate::hardware::format_nvidia_wddm_version(&device_name, &version);
            if short != version {
                format!("{} (WDDM {})", short, version)
            } else {
                version.clone()
            }
        } else {
            version.clone()
        };

        let (age_months, display_date, status, status_note) = if is_symbolic_vendor_date(&driver_date) {
            (
                None,
                format!("{} (fecha simbólica INF)", driver_date),
                DriverStatus::Optimal,
                "INF oficial de chipset instalado (Intel/fabricantes usan fechas simbólicas como 1968-07-17 para prioridad en Windows).".to_string(),
            )
        } else {
            let am = compute_age_months(&driver_date, today);
            let (st, note) = classify_driver_age(&category, am);
            let dd = if driver_date.is_empty() {
                "N/D".to_string()
            } else {
                driver_date.clone()
            };
            (am, dd, st, note)
        };

        let vendor = match_vendor_download_url(&device_name, &provider);

        entries.push(InstalledDriverEntry {
            device_name: display_name,
            category,
            provider,
            version: display_version,
            driver_date: display_date,
            age_months,
            status,
            status_note,
            vendor_url: vendor.map(|(u, _)| u.to_string()),
            vendor_label: vendor.map(|(_, l)| l.to_string()),
        });
    }

    let status_rank = |s: DriverStatus| match s {
        DriverStatus::Outdated => 0,
        DriverStatus::Aging => 1,
        DriverStatus::Optimal => 2,
        DriverStatus::Unknown => 3,
    };
    let cat_rank = |c: &str| match c {
        "GPU" => 0,
        "Red (Ethernet/Wi-Fi)" => 1,
        "Audio" => 2,
        "Chipset / PCI" => 3,
        "Almacenamiento" => 4,
        "Bluetooth" => 5,
        _ => 6,
    };

    entries.sort_by(|a, b| {
        status_rank(a.status)
            .cmp(&status_rank(b.status))
            .then_with(|| cat_rank(&a.category).cmp(&cat_rank(&b.category)))
            .then_with(|| a.device_name.cmp(&b.device_name))
    });

    let outdated_count = entries
        .iter()
        .filter(|e| e.status == DriverStatus::Outdated)
        .count();
    let aging_count = entries
        .iter()
        .filter(|e| e.status == DriverStatus::Aging)
        .count();

    Ok(DriverAuditSummary {
        scanned_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        total_scanned: entries.len(),
        outdated_count,
        aging_count,
        drivers: entries,
    })
}

pub fn check_windows_update_drivers() -> Result<Vec<WindowsUpdateDriverItem>, String> {
    let script = r#"
$ErrorActionPreference = 'Stop'
$session = New-Object -ComObject Microsoft.Update.Session
$searcher = $session.CreateUpdateSearcher()
$res = $searcher.Search("IsInstalled=0 and Type='Driver'")
$items = @()
foreach ($u in $res.Updates) {
    $dt = ''
    try {
        if ($u.DriverVerDate) { $dt = ([datetime]$u.DriverVerDate).ToString('yyyy-MM-dd') }
    } catch { $dt = '' }
    $items += [PSCustomObject]@{
        title = "$($u.Title)"
        driverModel = if ($u.DriverModel) { "$($u.DriverModel)" } else { 'Driver oficial WHQL' }
        driverClass = if ($u.DriverClass) { "$($u.DriverClass)" } else { 'Sistema' }
        driverVerDate = $dt
        sizeMb = [math]::Round(($u.MaxDownloadSize / 1MB), 1)
        isMandatory = [bool]$u.IsMandatory
    }
}
$items | ConvertTo-Json -Depth 3 -Compress
"#;

    let raw = run_powershell_with_timeout(script, std::time::Duration::from_secs(120))
        .map_err(|e| format!("No se pudo consultar Windows Update (¿sin conexión o servicio detenido?): {}", e))?;

    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok(Vec::new());
    }

    let mut parsed: Vec<WindowsUpdateDriverItem> = if trimmed.starts_with('[') {
        serde_json::from_str::<Vec<WindowsUpdateDriverItem>>(trimmed)
            .map_err(|e| format!("Error parseando drivers de Windows Update: {}", e))?
    } else {
        let single = serde_json::from_str::<WindowsUpdateDriverItem>(trimmed)
            .map_err(|e| format!("Error parseando driver de Windows Update: {}", e))?;
        vec![single]
    };

    for item in &mut parsed {
        if item.driver_ver_date.starts_with("1970-")
            || item.driver_ver_date.starts_with("1968-")
            || item.driver_ver_date.starts_with("2006-")
        {
            item.driver_ver_date.clear();
        }
    }

    Ok(parsed)
}

pub fn open_windows_optional_updates() -> Result<(), String> {
    Command::new("cmd.exe")
        .args(["/c", "start", "", "ms-settings:windowsupdate-optionalupdates"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("No se pudo abrir Actualizaciones Opcionales de Windows: {}", e))?;
    Ok(())
}

pub fn backup_third_party_drivers() -> Result<DriverBackupResult, String> {
    if !is_running_as_admin() {
        return Err("Respaldar drivers con pnputil requiere ejecutar TunigPulse como Administrador.".to_string());
    }

    let date_tag = Local::now().format("%Y-%m-%d_%H%M").to_string();
    let folder_name = format!("TunigPulse-DriverBackup-{}", date_tag);

    let dest_dir = std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .map(|p| p.join("Desktop").join(&folder_name))
        .unwrap_or_else(|_| app_data_dir().join("DriverBackups").join(&date_tag));

    let final_dir = if fs::create_dir_all(&dest_dir).is_ok() {
        dest_dir
    } else {
        let fallback = app_data_dir().join("DriverBackups").join(&date_tag);
        fs::create_dir_all(&fallback)
            .map_err(|e| format!("No se pudo crear carpeta de respaldo: {}", e))?;
        fallback
    };

    let dest_str = final_dir.to_string_lossy().to_string();
    let out = Command::new("pnputil.exe")
        .args(["/export-driver", "*", &dest_str])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("No se pudo ejecutar pnputil.exe: {}", e))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!(
            "pnputil devolvió error ({:?}): {}",
            out.status.code(),
            stderr
        ));
    }

    let exported_count = fs::read_dir(&final_dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .filter(|e| e.path().is_dir())
                .count()
        })
        .unwrap_or(0);

    let _ = Command::new("explorer.exe").arg(&dest_str).spawn();

    Ok(DriverBackupResult {
        backup_dir: dest_str.clone(),
        exported_count,
        message: format!(
            "Backup completado: {} paquetes de drivers exportados en '{}'.",
            exported_count, dest_str
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbox_2006_and_microsoft_drivers_are_filtered_out() {
        assert!(is_windows_inbox_driver("Microsoft", "10.0.26100.1", "2006-06-21"));
        assert!(is_windows_inbox_driver("Intel(R) PMT", "10.0.26100.9818", "2006-06-20"));
        assert!(!is_windows_inbox_driver("NVIDIA", "32.0.16.2114", "2026-10-26"));
        assert!(is_symbolic_vendor_date("1968-07-17"));
        assert!(!is_symbolic_vendor_date("2025-09-27"));
        assert!(is_ignored_virtual_driver("FxSound Audio Enhancer", "MEDIA"));
        assert!(!is_ignored_virtual_driver("Realtek High Definition Audio", "MEDIA"));
    }

    #[test]
    fn driver_age_classification_flags_old_gpu_drivers() {
        let (st_old, _) = classify_driver_age("GPU", Some(18));
        assert_eq!(st_old, DriverStatus::Outdated);

        let (st_aging, _) = classify_driver_age("GPU", Some(10));
        assert_eq!(st_aging, DriverStatus::Aging);

        let (st_ok, _) = classify_driver_age("GPU", Some(3));
        assert_eq!(st_ok, DriverStatus::Optimal);

        let (st_net_ok, _) = classify_driver_age("Red (Ethernet/Wi-Fi)", Some(10));
        assert_eq!(st_net_ok, DriverStatus::Optimal);
    }

    #[test]
    fn vendor_link_matcher_returns_official_urls() {
        let nv = match_vendor_download_url("NVIDIA GeForce RTX 4070", "NVIDIA").unwrap();
        assert!(nv.0.starts_with("https://www.nvidia.com/"));

        let amd = match_vendor_download_url("AMD Radeon RX 7800 XT", "Advanced Micro Devices, Inc.").unwrap();
        assert!(amd.0.starts_with("https://www.amd.com/"));

        let intel = match_vendor_download_url("Intel(R) Ethernet Controller I225-V", "Intel").unwrap();
        assert!(intel.0.starts_with("https://www.intel.com/"));

        let rtk = match_vendor_download_url("Realtek Gaming GbE Family Controller", "Realtek").unwrap();
        assert!(rtk.0.starts_with("https://www.realtek.com/"));
    }
}

use crate::benchmark::load_benchmark_history;
use crate::models::{ChassisType, CpuVendor, SystemProfile};
use crate::powershell::run_powershell;
use crate::security::{
    app_data_dir, has_rollback_entry, record_rollback_if_absent, revert_rollback_entry,
    RegistryBackupItem, RollbackActionKind, RollbackEntry,
};
use crate::tweaks::query_powercfg_ac_value;
use crate::updater::open_external_url;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use sysinfo::{ProcessesToUpdate, System};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const BALANCED_GUID: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const USB_SUBGROUP: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
const USB_SELECTIVE_SUSPEND: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";
const PCIE_SUBGROUP: &str = "501a4d13-42af-4429-9fd1-a8218c268e20";
const PCIE_ASPM: &str = "ee12f906-d277-404b-b6da-e5fa1a576df5";
const DISK_SUBGROUP: &str = "0012ee47-9041-4b5d-9b77-535fba8b1442";
const DISK_IDLE_TIMEOUT: &str = "6738e2c4-e8a5-4a42-b16a-e040e769756e";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OemInjectorItem {
    pub name: String,
    pub kind: String,
    pub status: String,
    pub running: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WpbtAudit {
    pub disable_wpbt_execution: bool,
    pub has_rollback: bool,
    pub detected_oem_injectors: Vec<OemInjectorItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StabilityEventItem {
    pub timestamp: String,
    pub provider: String,
    pub event_id: u32,
    pub level: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StabilityEventRadar {
    pub window_days: u32,
    pub whea_error_count: u32,
    pub nvlddmkm_reset_count: u32,
    pub gaming_services_error_count: u32,
    pub recent_events: Vec<StabilityEventItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MsiDeviceItem {
    pub device_name: String,
    pub category: String,
    pub pnp_instance_id: String,
    pub msi_supported: Option<bool>,
    pub recommended: bool,
    pub has_rollback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MixedStorageAudit {
    pub nvme_count: usize,
    pub sata_ssd_count: usize,
    pub hdd_count: usize,
    pub hdd_spindown_ac_secs: Option<u32>,
    pub hdd_spindown_has_rollback: bool,
    pub trim_enabled: Option<bool>,
    pub pagefile_on_hdd: bool,
    pub pagefile_locations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamingGpuAudit {
    pub detected_streaming_apps: Vec<String>,
    pub detected_cooler_displays: Vec<String>,
    pub hags_enabled: Option<bool>,
    pub hags_has_rollback: bool,
    pub hags_recommendation: String,
    pub gpu_name: Option<String>,
    pub gpu_idle_power_w: Option<f64>,
    pub gpu_power_limit_w: Option<f64>,
    pub gpu_core_clock_mhz: Option<u32>,
    pub gpu_mem_clock_mhz: Option<u32>,
    pub gpu_temp_c: Option<f64>,
    pub gpu_util_percent: Option<u32>,
    pub multimonitor_idle_power_warning: bool,
    pub afterburner_detected: bool,
    pub afterburner_power_polling_warning: bool,
    pub undervolt_guidance: Option<String>,
    pub sync_guidance: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsbControllerItem {
    pub name: String,
    pub manufacturer: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UtilityGuardAudit {
    pub file_extensions_visible: bool,
    pub ini_mode_has_rollback: bool,
    pub clipboard_service_ok: bool,
    pub game_pass_services_ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BiosChecklistItem {
    pub title: String,
    pub target_setting: String,
    pub status_hint: String,
    pub why_it_matters: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZenTimingFinding {
    pub severity: String,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZenTimingsAnalysis {
    pub analyzed_at: String,
    pub mclk_mhz: Option<f64>,
    pub uclk_mhz: Option<f64>,
    pub fclk_mhz: Option<f64>,
    pub ratio_mode: String,
    pub tcl: Option<u32>,
    pub trcd: Option<u32>,
    pub trp: Option<u32>,
    pub tras: Option<u32>,
    pub trc: Option<u32>,
    pub trfc: Option<u32>,
    pub trefi: Option<u32>,
    pub vsoc_v: Option<f64>,
    pub vdd_v: Option<f64>,
    pub vddq_v: Option<f64>,
    pub gdm: Option<String>,
    pub power_down: Option<String>,
    pub mcr: Option<String>,
    pub findings: Vec<ZenTimingFinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BiosAndRamLab {
    pub motherboard_vendor: String,
    pub motherboard_model: String,
    pub bios_version: String,
    pub bios_date: String,
    pub zen_timings_path: Option<String>,
    pub saved_zen_analysis: Option<ZenTimingsAnalysis>,
    pub bios_checklist: Vec<BiosChecklistItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoadmapStep {
    pub phase: String,
    pub id: String,
    pub title: String,
    pub status: String,
    pub detail: String,
    pub target_tab: Option<String>,
    pub action_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProLabScanReport {
    pub scanned_at: String,
    pub is_admin: bool,
    pub roadmap_score_percent: u8,
    pub roadmap_steps: Vec<RoadmapStep>,
    pub wpbt: WpbtAudit,
    pub stability: StabilityEventRadar,
    pub msi_devices: Vec<MsiDeviceItem>,
    pub storage: MixedStorageAudit,
    pub streaming_gpu: StreamingGpuAudit,
    pub usb_controllers: Vec<UsbControllerItem>,
    pub utility_guards: UtilityGuardAudit,
    pub bios_ram: BiosAndRamLab,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsProLabProbe {
    oem_injectors: Option<Vec<PsOemItem>>,
    events: Option<Vec<PsEventItem>>,
    msi_devices: Option<Vec<PsMsiItem>>,
    trim_raw: Option<String>,
    usb_controllers: Option<Vec<PsUsbItem>>,
    clipboard_ok: Option<bool>,
    game_pass_ok: Option<bool>,
    restore_point_count: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsOemItem {
    name: Option<String>,
    kind: Option<String>,
    status: Option<String>,
    running: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsEventItem {
    timestamp: Option<String>,
    provider: Option<String>,
    event_id: Option<u32>,
    level: Option<String>,
    summary: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsMsiItem {
    device_name: Option<String>,
    category: Option<String>,
    pnp_instance_id: Option<String>,
    msi_supported: Option<bool>,
    recommended: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsUsbItem {
    name: Option<String>,
    manufacturer: Option<String>,
    status: Option<String>,
}

fn read_reg_dword(hive: winreg::HKEY, subkey: &str, value_name: &str) -> Option<u32> {
    RegKey::predef(hive)
        .open_subkey(subkey)
        .ok()?
        .get_value::<u32, _>(value_name)
        .ok()
}

fn write_reg_dword(
    hive: winreg::HKEY,
    subkey: &str,
    value_name: &str,
    val: u32,
) -> Result<(), String> {
    let (key, _) = RegKey::predef(hive)
        .create_subkey(subkey)
        .map_err(|e| format!("Error accediendo a {}: {}", subkey, e))?;
    key.set_value(value_name, &val)
        .map_err(|e| format!("Error escribiendo {}: {}", value_name, e))
}

fn backup_reg_dword(
    hive_name: &str,
    hive: winreg::HKEY,
    subkey: &str,
    value_name: &str,
) -> RegistryBackupItem {
    RegistryBackupItem {
        hive: hive_name.to_string(),
        subkey: subkey.to_string(),
        value_name: value_name.to_string(),
        value_kind: "dword".to_string(),
        previous_dword: read_reg_dword(hive, subkey, value_name),
        previous_string: None,
    }
}

pub fn parse_trim_output(raw: &str) -> Option<bool> {
    for line in raw.lines() {
        let lower = line.to_lowercase();
        if lower.contains("ntfs") && lower.contains("disabledeletenotify") {
            if let Some((_, rhs)) = line.split_once('=') {
                let first_token = rhs.split_whitespace().next().unwrap_or("");
                if first_token == "0" {
                    return Some(true);
                } else if first_token == "1" {
                    return Some(false);
                }
            }
        }
    }
    for line in raw.lines() {
        let lower = line.to_lowercase();
        if lower.contains("disabledeletenotify") {
            if let Some((_, rhs)) = line.split_once('=') {
                let first_token = rhs.split_whitespace().next().unwrap_or("");
                if first_token == "0" {
                    return Some(true);
                } else if first_token == "1" {
                    return Some(false);
                }
            }
        }
    }
    None
}

pub fn recommend_hags(gpu_name: &str, has_streaming: bool) -> String {
    let upper = gpu_name.to_uppercase();
    let is_rtx_40_50 = upper.contains("RTX 40") || upper.contains("RTX 50");
    let is_rtx_30 = upper.contains("RTX 30");

    if has_streaming {
        if is_rtx_40_50 {
            "Test A/B recomendado: RTX 40/50 usa HAGS para Frame Generation, pero con streaming activo en la misma PC conviene medir 1% Lows y frames perdidos con HAGS ON vs OFF.".to_string()
        } else if is_rtx_30 {
            "Priorizar HAGS OFF: en NVIDIA Ampere (serie RTX 30) sin Frame Gen nativo, HAGS activo suele competir con el compositor del stream (Meld/OBS) y provocar micro-tirones o dropped frames.".to_string()
        } else {
            "Priorizar HAGS OFF al streamear en una sola PC para evitar contención en la cola del compositor GPU (validar con prueba A/B).".to_string()
        }
    } else if is_rtx_40_50 {
        "Recomendado HAGS ON: necesario para habilitar DLSS Frame Generation en RTX 40/50.".to_string()
    } else if is_rtx_30 {
        "Neutral / Test A/B: RTX 30 no tiene DLSS Frame Gen nativo; probá OFF vs ON en tus juegos según estabilidad de 1% Lows.".to_string()
    } else {
        "Opcional / Test A/B según motor gráfico y uso de overlays.".to_string()
    }
}

fn zen_analysis_path() -> PathBuf {
    app_data_dir().join("zentimings_analysis.json")
}

pub fn load_saved_zentimings() -> Option<ZenTimingsAnalysis> {
    let raw = fs::read_to_string(zen_analysis_path()).ok()?;
    serde_json::from_str::<ZenTimingsAnalysis>(&raw).ok()
}

pub fn clear_saved_zentimings() -> Result<(), String> {
    let path = zen_analysis_path();
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("No se pudo limpiar análisis ZenTimings: {}", e))?;
    }
    Ok(())
}

fn save_zentimings_analysis(analysis: &ZenTimingsAnalysis) -> Result<(), String> {
    let json = serde_json::to_string_pretty(analysis)
        .map_err(|e| format!("Error serializando ZenTimings: {}", e))?;
    fs::write(zen_analysis_path(), json)
        .map_err(|e| format!("Error guardando ZenTimings: {}", e))
}

fn find_zentimings_exe() -> Option<String> {
    let user_profile = std::env::var("USERPROFILE").unwrap_or_default();
    let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let program_files = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_string());
    let program_files_x86 =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".to_string());

    let candidates = [
        format!(r"{}\ZenTimings\ZenTimings.exe", program_files),
        format!(r"{}\ZenTimings\ZenTimings.exe", program_files_x86),
        format!(r"{}\Programs\ZenTimings\ZenTimings.exe", local_app_data),
        format!(r"{}\Desktop\ZenTimings\ZenTimings.exe", user_profile),
        format!(r"{}\Desktop\ZenTimings.exe", user_profile),
        format!(r"{}\Downloads\ZenTimings.exe", user_profile),
        format!(r"{}\Downloads\ZenTimings\ZenTimings.exe", user_profile),
        r"C:\Tools\ZenTimings\ZenTimings.exe".to_string(),
    ];

    candidates.into_iter().find(|p| Path::new(p).is_file())
}

fn detect_streaming_and_displays(sys: &System) -> (Vec<String>, Vec<String>) {
    let mut streaming = Vec::new();
    let mut displays = Vec::new();

    let local_app_data = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let prog_files = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_string());
    let prog_x86 =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".to_string());

    let running_names: Vec<String> = sys
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .collect();

    let meld_paths = [
        format!(r"{}\Meld Studio\MeldStudio.exe", local_app_data),
        format!(r"{}\Programs\Meld Studio\MeldStudio.exe", local_app_data),
        format!(r"{}\Meld Studio\MeldStudio.exe", prog_files),
        format!(r"{}\MeldStudio\MeldStudio.exe", prog_files),
        format!(r"{}\Meld Studio\Meld Studio.exe", local_app_data),
    ];
    let meld_running = running_names
        .iter()
        .any(|n| n == "meldstudio.exe" || n == "meld.exe" || n.starts_with("meldstudio"));
    if meld_running || meld_paths.iter().any(|p| Path::new(p).exists()) {
        streaming.push(if meld_running {
            "Meld Studio (Activo)".to_string()
        } else {
            "Meld Studio (Instalado)".to_string()
        });
    }

    let obs_paths = [
        format!(r"{}\obs-studio\bin\64bit\obs64.exe", prog_files),
        format!(r"{}\obs-studio\bin\64bit\obs64.exe", prog_x86),
    ];
    let obs_running = running_names
        .iter()
        .any(|n| n == "obs64.exe" || n == "obs32.exe");
    if obs_running || obs_paths.iter().any(|p| Path::new(p).exists()) {
        streaming.push(if obs_running {
            "OBS Studio (Activo)".to_string()
        } else {
            "OBS Studio (Instalado)".to_string()
        });
    }

    let trcc_running = running_names
        .iter()
        .any(|n| n == "trcc.exe" || n == "trcccontrol.exe" || n.starts_with("thermalright"));
    let trcc_paths = [
        format!(r"{}\TRCC\TRCC.exe", prog_x86),
        format!(r"{}\TRCC\TRCC.exe", prog_files),
        format!(r"{}\Thermalright\TRCC\TRCC.exe", prog_files),
        format!(r"{}\Thermalright\TRCC\TRCC.exe", prog_x86),
    ];
    if trcc_running || trcc_paths.iter().any(|p| Path::new(p).exists()) {
        displays.push(if trcc_running {
            "Thermalright TRCC (Activo)".to_string()
        } else {
            "Thermalright TRCC (Instalado)".to_string()
        });
    }

    if running_names.iter().any(|n| n.contains("nzxt cam")) {
        displays.push("NZXT CAM (Activo)".to_string());
    }
    if running_names.iter().any(|n| n.contains("l-connect")) {
        displays.push("Lian Li L-Connect (Activo)".to_string());
    }
    if running_names.iter().any(|n| n.starts_with("icue")) {
        displays.push("Corsair iCUE (Activo)".to_string());
    }

    (streaming, displays)
}

struct NvidiaQuickTelemetry {
    name: String,
    temp_c: Option<f64>,
    power_w: Option<f64>,
    power_limit_w: Option<f64>,
    core_clock_mhz: Option<u32>,
    mem_clock_mhz: Option<u32>,
    util_percent: Option<u32>,
}

fn query_nvidia_prolab() -> Option<NvidiaQuickTelemetry> {
    let out = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,temperature.gpu,power.draw,power.limit,clocks.gr,clocks.mem,utilization.gpu",
            "--format=csv,noheader,nounits",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;

    if !out.status.success() {
        return None;
    }

    let line = String::from_utf8_lossy(&out.stdout).lines().next()?.trim().to_string();
    let p: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
    if p.len() < 7 {
        return None;
    }
    let parse_f = |s: &str| -> Option<f64> {
        if s.is_empty() || s.eq_ignore_ascii_case("N/A") || s.eq_ignore_ascii_case("[N/A]") {
            None
        } else {
            s.parse::<f64>().ok()
        }
    };
    let parse_u = |s: &str| -> Option<u32> { parse_f(s).map(|v| v.round().max(0.0) as u32) };

    Some(NvidiaQuickTelemetry {
        name: p[0].to_string(),
        temp_c: parse_f(p[1]),
        power_w: parse_f(p[2]).map(|v| (v * 10.0).round() / 10.0),
        power_limit_w: parse_f(p[3]).map(|v| (v * 10.0).round() / 10.0),
        core_clock_mhz: parse_u(p[4]),
        mem_clock_mhz: parse_u(p[5]),
        util_percent: parse_u(p[6]),
    })
}

fn inspect_afterburner() -> (bool, bool) {
    let prog_x86 =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".to_string());
    let prog_files = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_string());

    let candidates = [
        PathBuf::from(&prog_x86).join("MSI Afterburner"),
        PathBuf::from(&prog_files).join("MSI Afterburner"),
    ];

    let Some(dir) = candidates.into_iter().find(|d| d.join("MSIAfterburner.exe").is_file()) else {
        return (false, false);
    };

    let cfg_path = dir.join("MSIAfterburner.cfg");
    let Ok(raw) = fs::read_to_string(&cfg_path) else {
        return (true, false);
    };

    let mut polling_warning = false;
    let mut in_power_section = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let lower = trimmed.to_lowercase();
            in_power_section = lower.contains("power") && !lower.contains("limit");
        } else if in_power_section {
            let lower = trimmed.to_lowercase();
            if lower == "showinosd=1"
                || lower == "showintray=1"
                || lower == "showinlcd=1"
                || lower == "enabled=1"
            {
                polling_warning = true;
                break;
            }
        }
    }

    (true, polling_warning)
}

fn build_undervolt_guidance(gpu_name: &str, has_streaming: bool) -> Option<String> {
    let upper = gpu_name.to_uppercase();
    if upper.is_empty() {
        return None;
    }

    let nvenc_note = if has_streaming {
        " Al streamear en paralelo, validá la curva con NVENC codificando en Meld/OBS (suele pedir +15 a +25 mV sobre un undervolt solo-gaming)."
    } else {
        ""
    };

    if upper.contains("3090") || upper.contains("3080") {
        Some(format!(
            "En {} (Ampere de ~350W), el límite de potencia suele causar rebote de frecuencia. En MSI Afterburner (Ctrl+F), probá aplanar la curva alrededor de 1860–1905 MHz @ 850–875 mV y monitoreá GDDR6X Memory Junction (< 96 °C).{}",
            gpu_name, nvenc_note
        ))
    } else if upper.contains("RTX 40") || upper.contains("RTX 50") {
        Some(format!(
            "En {}, un undervolt suave o límite de potencia al 80–85% mantiene casi el 98% del rendimiento bajando calor y ruido.{}",
            gpu_name, nvenc_note
        ))
    } else if upper.contains("RTX") || upper.contains("GTX") || upper.contains("RADEON RX") {
        Some(format!(
            "En {}, revisá curvas de ventilación sin saltos bruscos de Fan Stop y verificá temperaturas HotSpot bajo carga sostenida.{}",
            gpu_name, nvenc_note
        ))
    } else {
        None
    }
}

fn build_sync_guidance(monitors_count: usize, has_streaming: bool) -> String {
    if has_streaming && monitors_count >= 2 {
        "Multi-monitor sin VRR + Streaming: usá V-Sync OFF + NVIDIA Reflex ON en competitivos, o capá FPS con RTSS dejando ~5–8% de margen libre en GPU (evita que la GPU al 99% ahogue el compositor de Meld Studio). Si hay tearing molesto en AAA con FPS sobrados, probá Fast Sync por perfil.".to_string()
    } else if monitors_count >= 2 {
        "Multi-monitor de refresco fijo (sin FreeSync/G-Sync): evitá limitar a 'Hz - 3' (causa tearing lento). Usá V-Sync OFF + Reflex en shooters, o Fast Sync / RTSS Scanline Sync por perfil en juegos AAA.".to_string()
    } else {
        "Monitor de refresco fijo: usá V-Sync OFF + Reflex para mínima latencia, o Fast Sync si superás holgadamente los Hz del panel y querés eliminar tearing.".to_string()
    }
}

fn build_bios_checklist(profile: &SystemProfile) -> Vec<BiosChecklistItem> {
    let mut items = Vec::new();
    let mb_upper = profile.motherboard.manufacturer.to_uppercase();
    let is_asus = mb_upper.contains("ASUS");

    if is_asus {
        items.push(BiosChecklistItem {
            title: "ASUS Armoury Crate Auto-Install".to_string(),
            target_setting: "Tool → ASUS Armoury Crate → Disabled (o Bloqueo WPBT aquí)".to_string(),
            status_hint: "Recomendado deshabilitar".to_string(),
            why_it_matters: "Evita que la motherboard re-inyecte AsusUpdateCheck y servicios residentes tras formatear o reiniciar.".to_string(),
        });
    }

    if profile.cpu.vendor == CpuVendor::Amd {
        items.push(BiosChecklistItem {
            title: "Global C-States & PSS Support".to_string(),
            target_setting: "Enabled".to_string(),
            status_hint: "Requerido para Zen 4/5".to_string(),
            why_it_matters: "Permite que Precision Boost 2 y CPPC2 duerman núcleos inactivos y eleven el boost de los núcleos activos bajo carga.".to_string(),
        });
        items.push(BiosChecklistItem {
            title: "Gráficos Integrados (iGPU) en Ryzen AM5".to_string(),
            target_setting: "Disabled (si todos los monitores van a la GPU dedicada)".to_string(),
            status_hint: if profile.gpus.len() > 1 { "Revisar: múltiples GPUs detectadas".to_string() } else { "Óptimo si solo usás GPU dedicada".to_string() },
            why_it_matters: "Libera RAM reservada (UMA), baja consumo del SoC/IOD y evita que DX12/apps elijan el adaptador integrado por error.".to_string(),
        });
    }

    let rebar_ok = profile.gpus.iter().any(|g| g.rebar_enabled == Some(true));
    items.push(BiosChecklistItem {
        title: "Above 4G Decoding + Resizable BAR".to_string(),
        target_setting: "Enabled".to_string(),
        status_hint: if rebar_ok { "Detectado Activo en Windows".to_string() } else { "Verificar en BIOS".to_string() },
        why_it_matters: "Permite acceso completo del CPU a la VRAM de la GPU (+3% a +10% en motores DX12/Vulkan compatibles).".to_string(),
    });

    items.push(BiosChecklistItem {
        title: "Perfil RAM EXPO/XMP & Ratio 1:1".to_string(),
        target_setting: "MCLK = UCLK (1:1) · Perfil estable guardado".to_string(),
        status_hint: format!("Actual: {} MT/s ({})", profile.ram.configured_speed_mhz, profile.ram.channel_mode),
        why_it_matters: "En AM5 DDR5, mantener UCLK=MCLK en 1:1 (hasta ~6000-6400 MT/s) entrega menor latencia de memoria que subir velocidad cayendo a 1:2.".to_string(),
    });

    items
}

fn run_prolab_probe() -> PsProLabProbe {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'

$oemServices = @('AsusUpdateCheck','ArmouryCrateService','ArmouryCrateControlInterface','AsusCertService','LightingService','GCCService','MSI_Center_Service')
$oemList = @()
foreach ($svcName in $oemServices) {
  $svc = Get-Service -Name $svcName -ErrorAction SilentlyContinue
  if ($svc) {
    $oemList += [PSCustomObject]@{
      name = $svc.Name
      kind = 'Servicio OEM'
      status = $svc.Status.ToString()
      running = ($svc.Status -eq 'Running')
    }
  }
}
foreach ($bin in @('C:\Windows\System32\AsusUpdateCheck.exe','C:\Windows\System32\AsusDownLoadLicense.exe')) {
  if (Test-Path $bin) {
    $oemList += [PSCustomObject]@{
      name = (Split-Path $bin -Leaf)
      kind = 'Binario WPBT'
      status = 'Presente en System32'
      running = $false
    }
  }
}

$since = (Get-Date).AddDays(-7)
$eventsList = @()
try {
  $sysEv = Get-WinEvent -FilterHashtable @{ LogName='System'; StartTime=$since; ProviderName=@('Microsoft-Windows-WHEA-Logger','nvlddmkm','Display') } -MaxEvents 25 -ErrorAction Stop
  foreach ($e in $sysEv) {
    $msg = if ($e.Message) { ($e.Message -replace '\s+', ' ').Trim() } else { '' }
    if ($msg.Length -gt 180) { $msg = $msg.Substring(0, 180) + '...' }
    $eventsList += [PSCustomObject]@{
      timestamp = $e.TimeCreated.ToString('yyyy-MM-dd HH:mm')
      provider = $e.ProviderName
      eventId = [uint32]$e.Id
      level = $e.LevelDisplayName
      summary = $msg
    }
  }
} catch {}

try {
  $appEv = Get-WinEvent -FilterHashtable @{ LogName='Application'; StartTime=$since; Level=1,2 } -MaxEvents 40 -ErrorAction Stop | Where-Object { $_.ProviderName -match 'GamingServices|Xbox' } | Select-Object -First 8
  foreach ($e in $appEv) {
    $msg = if ($e.Message) { ($e.Message -replace '\s+', ' ').Trim() } else { '' }
    if ($msg.Length -gt 180) { $msg = $msg.Substring(0, 180) + '...' }
    $eventsList += [PSCustomObject]@{
      timestamp = $e.TimeCreated.ToString('yyyy-MM-dd HH:mm')
      provider = $e.ProviderName
      eventId = [uint32]$e.Id
      level = $e.LevelDisplayName
      summary = $msg
    }
  }
} catch {}

$checkMsi = {
  param($pnp, $cat, $rec)
  foreach ($d in $pnp) {
    if (-not $d.InstanceId -or $d.InstanceId -notmatch '^PCI\\') { continue }
    $regPath = "HKLM:\SYSTEM\CurrentControlSet\Enum\$($d.InstanceId)\Device Parameters\Interrupt Management\MessageSignaledInterruptProperties"
    $msiVal = $null
    if (Test-Path $regPath) {
      $prop = Get-ItemProperty -Path $regPath -ErrorAction SilentlyContinue
      if ($null -ne $prop.MSISupported) {
        $msiVal = ([int]$prop.MSISupported -eq 1)
      }
    }
    [PSCustomObject]@{
      deviceName = $d.FriendlyName
      category = $cat
      pnpInstanceId = $d.InstanceId
      msiSupported = $msiVal
      recommended = $rec
    }
  }
}
$msiList = @()
$dispDevs = @(Get-PnpDevice -Class Display -Status OK -ErrorAction SilentlyContinue)
$msiList += & $checkMsi $dispDevs 'GPU' $true
$nvmeDevs = @(Get-PnpDevice -Class SCSIAdapter -Status OK -ErrorAction SilentlyContinue | Where-Object { $_.FriendlyName -match 'NVMe|NVM Express' })
$msiList += & $checkMsi $nvmeDevs 'NVMe' $true
$netDevs = @(Get-PnpDevice -Class Net -Status OK -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -match '^PCI\\' })
$msiList += & $checkMsi $netDevs 'Red PCIe' $true

$trimOut = (fsutil behavior query DisableDeleteNotify 2>&1) -join "`n"

$usbList = @(Get-CimInstance Win32_USBController -ErrorAction SilentlyContinue | ForEach-Object {
  [PSCustomObject]@{
    name = $_.Name
    manufacturer = $_.Manufacturer
    status = $_.Status
  }
})

$cbSvc = Get-Service -Name 'cbdhsvc*' -ErrorAction SilentlyContinue | Select-Object -First 1
$clipOk = ($null -ne $cbSvc) -and ($cbSvc.StartType -ne 'Disabled')

$gsSvc = Get-Service -Name 'GamingServices' -ErrorAction SilentlyContinue
$xblSvc = Get-Service -Name 'XblAuthManager' -ErrorAction SilentlyContinue
$gpOk = ($null -eq $gsSvc -or $gsSvc.StartType -ne 'Disabled') -and ($null -eq $xblSvc -or $xblSvc.StartType -ne 'Disabled')

$rpCount = try { @(Get-CimInstance -Namespace root\default -ClassName SystemRestore -ErrorAction Stop).Count } catch { 0 }

[PSCustomObject]@{
  oemInjectors = @($oemList)
  events = @($eventsList)
  msiDevices = @($msiList)
  trimRaw = $trimOut
  usbControllers = @($usbList)
  clipboardOk = $clipOk
  gamePassOk = $gpOk
  restorePointCount = [uint32]$rpCount
} | ConvertTo-Json -Depth 4 -Compress
"#;

    let Ok(raw) = run_powershell(script) else {
        return PsProLabProbe {
            oem_injectors: None,
            events: None,
            msi_devices: None,
            trim_raw: None,
            usb_controllers: None,
            clipboard_ok: None,
            game_pass_ok: None,
            restore_point_count: None,
        };
    };

    serde_json::from_str::<PsProLabProbe>(&raw).unwrap_or(PsProLabProbe {
        oem_injectors: None,
        events: None,
        msi_devices: None,
        trim_raw: None,
        usb_controllers: None,
        clipboard_ok: None,
        game_pass_ok: None,
        restore_point_count: None,
    })
}

pub fn is_valid_pci_instance_id(id: &str) -> bool {
    let trimmed = id.trim();
    if trimmed.len() < 5 || trimmed.len() > 200 || trimmed.contains("..") {
        return false;
    }
    if !trimmed[..4].eq_ignore_ascii_case(r"PCI\") {
        return false;
    }
    trimmed.chars().all(|c| {
        c.is_ascii_alphanumeric() || matches!(c, '\\' | '&' | '_' | '-' | '.')
    })
}

fn msi_tweak_id(instance_id: &str) -> String {
    let slug: String = instance_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    format!("prolab_msi_{}", slug)
}

pub struct RoadmapContext<'a> {
    pub profile: &'a SystemProfile,
    pub restore_point_count: u32,
    pub wpbt: &'a WpbtAudit,
    pub stability: &'a StabilityEventRadar,
    pub msi_devices: &'a [MsiDeviceItem],
    pub storage: &'a MixedStorageAudit,
    pub streaming_gpu: &'a StreamingGpuAudit,
    pub utility_guards: &'a UtilityGuardAudit,
    pub bios_ram: &'a BiosAndRamLab,
    pub usb_suspend_off: bool,
    pub pcie_aspm_off: bool,
    pub mouse_accel_off: bool,
    pub ads_widgets_off: bool,
    pub has_benchmark_run: bool,
}

pub fn build_roadmap_0_to_100(ctx: &RoadmapContext<'_>) -> (u8, Vec<RoadmapStep>) {
    let p = ctx.profile;
    let is_laptop = p.os.chassis == ChassisType::Laptop;
    let mut steps = Vec::with_capacity(10);

    // 1. Fase 0 - Restore Point
    steps.push(RoadmapStep {
        phase: "Fase 0".to_string(),
        id: "step_restore_point".to_string(),
        title: "Punto de Restauración y Respaldo".to_string(),
        status: if ctx.restore_point_count > 0 { "done" } else { "attention" }.to_string(),
        detail: if ctx.restore_point_count > 0 {
            format!("{} punto(s) de restauración disponibles en Windows.", ctx.restore_point_count)
        } else {
            "No se detectaron puntos de restauración recientes. Creá uno antes de tocar el sistema.".to_string()
        },
        target_tab: Some("security".to_string()),
        action_label: Some("Ir a Seguridad".to_string()),
    });

    // 2. Fase 0 - Stability Radar
    let stab_ok = ctx.stability.whea_error_count == 0 && ctx.stability.nvlddmkm_reset_count == 0;
    steps.push(RoadmapStep {
        phase: "Fase 0".to_string(),
        id: "step_stability_radar".to_string(),
        title: "Estabilidad Silenciosa (WHEA / nvlddmkm 7d)".to_string(),
        status: if stab_ok { "done" } else { "attention" }.to_string(),
        detail: if stab_ok {
            "0 errores WHEA-Logger y 0 resets de driver gráfico en los últimos 7 días.".to_string()
        } else {
            format!(
                "Detectados {} WHEA y {} nvlddmkm/Display en 7 días. Revisá voltajes/undervolt/cables.",
                ctx.stability.whea_error_count, ctx.stability.nvlddmkm_reset_count
            )
        },
        target_tab: Some("prolab:forensics".to_string()),
        action_label: Some("Ver Radar".to_string()),
    });

    // 3. Fase 1 - Platform, BIOS, ReBAR & WPBT
    let chipset_ok = p.cpu.vendor != CpuVendor::Amd || p.cpu.amd_chipset_driver_ok != Some(false);
    let rebar_missing = p
        .gpus
        .iter()
        .any(|g| g.vram_gb >= 6.0 && g.rebar_enabled != Some(true));
    let ram_ok = !p.ram.suspected_no_xmp && !p.ram.suspected_wrong_slots;
    let oem_running = ctx.wpbt.detected_oem_injectors.iter().any(|o| o.running);
    let wpbt_ok = ctx.wpbt.disable_wpbt_execution || !oem_running;

    let mut plat_issues = Vec::new();
    if !chipset_ok {
        plat_issues.push("driver Chipset AMD faltante");
    }
    if rebar_missing {
        plat_issues.push("Resizable BAR inactivo en GPU");
    }
    if !ram_ok {
        plat_issues.push("RAM sin XMP/EXPO o en slots contiguos");
    }
    if !wpbt_ok {
        plat_issues.push("servicios OEM/Armoury Crate activos");
    }

    steps.push(RoadmapStep {
        phase: "Fase 1".to_string(),
        id: "step_platform_bios_wpbt".to_string(),
        title: "Plataforma, BIOS, ReBAR & WPBT OEM".to_string(),
        status: if plat_issues.is_empty() { "done" } else { "attention" }.to_string(),
        detail: if plat_issues.is_empty() {
            format!(
                "{} {} (BIOS {}), ReBAR/RAM OK y sin inyección OEM activa.",
                p.motherboard.manufacturer, p.motherboard.product, p.motherboard.bios_version
            )
        } else {
            format!("Pendiente revisar: {}.", plat_issues.join(", "))
        },
        target_tab: Some("prolab:zentimings_bios".to_string()),
        action_label: Some("Ver BIOS & WPBT".to_string()),
    });

    // 4. Fase 2 - Power Hardware-Aware
    let is_balanced = p.power_and_gaming.plan_kind == "Balanced"
        || p.power_and_gaming.plan_kind == "AmdRyzenBalanced";
    let power_ok = if is_laptop {
        is_balanced
    } else {
        is_balanced && ctx.usb_suspend_off && ctx.pcie_aspm_off
    };
    steps.push(RoadmapStep {
        phase: "Fase 2".to_string(),
        id: "step_power_hardware_aware".to_string(),
        title: "Energía Hardware-Aware (CPPC2 / ASPM / USB)".to_string(),
        status: if power_ok { "done" } else { "attention" }.to_string(),
        detail: if power_ok {
            "Plan Equilibrado + USB Selective Suspend OFF + PCIe ASPM OFF verificados.".to_string()
        } else {
            format!(
                "Plan: {} · USB Suspend OFF: {} · PCIe ASPM OFF: {}.",
                p.power_and_gaming.active_plan_name,
                if ctx.usb_suspend_off { "Sí" } else { "No" },
                if ctx.pcie_aspm_off { "Sí" } else { "No" }
            )
        },
        target_tab: Some("tweaks".to_string()),
        action_label: Some("Ir a Optimización".to_string()),
    });

    // 5. Fase 2 - Gaming Flags, Game Pass & .ini
    let gaming_ok = p.power_and_gaming.game_mode_enabled
        && !p.power_and_gaming.game_dvr_background_recording
        && ctx.mouse_accel_off
        && ctx.utility_guards.clipboard_service_ok
        && ctx.utility_guards.game_pass_services_ok;
    steps.push(RoadmapStep {
        phase: "Fase 2".to_string(),
        id: "step_gaming_flags".to_string(),
        title: "Gaming Flags, Game Pass & Modo .ini".to_string(),
        status: if gaming_ok { "done" } else { "attention" }.to_string(),
        detail: if gaming_ok {
            "Game Mode ON, GameDVR OFF, Mouse 1:1, cbdhsvc (Recortes) y Game Pass intactos.".to_string()
        } else {
            format!(
                "GameMode: {} · GameDVR: {} · Mouse 1:1: {} · Recortes/GamePass OK: {}/{}.",
                if p.power_and_gaming.game_mode_enabled { "ON" } else { "OFF" },
                if p.power_and_gaming.game_dvr_background_recording { "ON" } else { "OFF" },
                if ctx.mouse_accel_off { "Sí" } else { "No" },
                if ctx.utility_guards.clipboard_service_ok { "Sí" } else { "No" },
                if ctx.utility_guards.game_pass_services_ok { "Sí" } else { "No" }
            )
        },
        target_tab: Some("tweaks".to_string()),
        action_label: Some("Ajustar en Tweaks".to_string()),
    });

    // 6. Fase 2 - Debloat
    steps.push(RoadmapStep {
        phase: "Fase 2".to_string(),
        id: "step_debloat_safelist".to_string(),
        title: "Debloater Quirúrgico (Sin romper Game Pass)".to_string(),
        status: if ctx.ads_widgets_off { "done" } else { "optional" }.to_string(),
        detail: if ctx.ads_widgets_off {
            "Anuncios/Widgets apagados. Game Pass, Calculadora, Bloc de notas y Recortes protegidos."
                .to_string()
        } else {
            "Podés quitar apps preinstaladas (Clima, Noticias, Clipchamp) manteniendo Game Pass, Calculadora, Bloc de notas y Recortes blindados.".to_string()
        },
        target_tab: Some("debloat".to_string()),
        action_label: Some("Abrir Debloater".to_string()),
    });

    // 7. Fase 3 - PCIe MSI Mode
    let msi_all_on = !ctx.msi_devices.is_empty()
        && ctx
            .msi_devices
            .iter()
            .all(|d| d.msi_supported == Some(true));
    steps.push(RoadmapStep {
        phase: "Fase 3".to_string(),
        id: "step_pcie_msi".to_string(),
        title: "Interrupciones PCIe (Modo MSI)".to_string(),
        status: if msi_all_on { "done" } else { "attention" }.to_string(),
        detail: if msi_all_on {
            format!("{} dispositivo(s) PCIe (GPU/NVMe/Red) operando en Modo MSI.", ctx.msi_devices.len())
        } else if ctx.msi_devices.is_empty() {
            "No se enumeraron dispositivos PCIe en la auditoría actual.".to_string()
        } else {
            let pending = ctx
                .msi_devices
                .iter()
                .filter(|d| d.msi_supported != Some(true))
                .count();
            format!("{} dispositivo(s) PCIe sin MSISupported=1. Activables en 1 clic con rollback.", pending)
        },
        target_tab: Some("prolab:forensics".to_string()),
        action_label: Some("Revisar Modo MSI".to_string()),
    });

    // 8. Fase 3 - GPU, HAGS & Streaming
    let has_streaming = !ctx.streaming_gpu.detected_streaming_apps.is_empty();
    let gpu_upper = ctx
        .streaming_gpu
        .gpu_name
        .as_deref()
        .unwrap_or("")
        .to_uppercase();
    let is_rtx_30 = gpu_upper.contains("RTX 30");
    let bad_hags = has_streaming && is_rtx_30 && ctx.streaming_gpu.hags_enabled == Some(true);
    let gpu_warn = ctx.streaming_gpu.multimonitor_idle_power_warning
        || ctx.streaming_gpu.afterburner_power_polling_warning
        || bad_hags;

    steps.push(RoadmapStep {
        phase: "Fase 3".to_string(),
        id: "step_gpu_streaming".to_string(),
        title: "GPU, HAGS, Multimonitor & Streaming Lab".to_string(),
        status: if gpu_warn {
            "attention"
        } else if !has_streaming || !is_rtx_30 || ctx.streaming_gpu.hags_enabled == Some(false) {
            "done"
        } else {
            "optional"
        }
        .to_string(),
        detail: if gpu_warn {
            "Se detectó alerta en reposo multimonitor, sondeo GPU Power en Afterburner o HAGS ON con RTX 30 + streaming.".to_string()
        } else {
            "Sin alertas críticas de consumo/Afterburner. Revisá guía de Undervolt Ctrl+F y Sync en GPU Lab.".to_string()
        },
        target_tab: Some("prolab:gpu_stream".to_string()),
        action_label: Some("Abrir GPU Lab".to_string()),
    });

    // 9. Fase 4 - Mixed Storage
    let storage_ok = ctx.storage.trim_enabled != Some(false)
        && !ctx.storage.pagefile_on_hdd
        && (ctx.storage.hdd_count == 0
            || is_laptop
            || ctx.storage.hdd_spindown_ac_secs == Some(0));
    steps.push(RoadmapStep {
        phase: "Fase 4".to_string(),
        id: "step_mixed_storage".to_string(),
        title: "Almacenamiento Mixto (NVMe / SSD / HDD)".to_string(),
        status: if storage_ok { "done" } else { "attention" }.to_string(),
        detail: if storage_ok {
            format!(
                "TRIM OK, Pagefile fuera de HDD y Spin-Down HDD controlado ({} NVMe · {} SSD · {} HDD).",
                ctx.storage.nvme_count, ctx.storage.sata_ssd_count, ctx.storage.hdd_count
            )
        } else {
            "Revisá TRIM NTFS, Pagefile en HDD o apagado automático (spin-down) de tu disco mecánico.".to_string()
        },
        target_tab: Some("prolab:forensics".to_string()),
        action_label: Some("Revisar Discos".to_string()),
    });

    // 10. Fase 4 & 5 - Network, ZenTimings & Benchmark
    let closing_ok = ctx.bios_ram.saved_zen_analysis.is_some() || ctx.has_benchmark_run;
    steps.push(RoadmapStep {
        phase: "Fase 4 & 5".to_string(),
        id: "step_net_zen_bench".to_string(),
        title: "Red, ZenTimings & Benchmark Antes/Después".to_string(),
        status: if closing_ok { "done" } else { "optional" }.to_string(),
        detail: if closing_ok {
            "Tenés evaluación ZenTimings o Benchmark guardado. Completá la auditoría de Red & Latencia (EEE/DNS/Upload).".to_string()
        } else {
            "Corré un Benchmark Express (antes/después), validá ZenTimings y revisá EEE/DNS en Red & Latencia.".to_string()
        },
        target_tab: Some("benchmark".to_string()),
        action_label: Some("Ir a Benchmark".to_string()),
    });

    let done_count = steps.iter().filter(|s| s.status == "done").count();
    let score = ((done_count as f64 / steps.len() as f64) * 100.0).round() as u8;
    (score, steps)
}

pub fn scan_pro_lab(profile: &SystemProfile, is_admin: bool) -> ProLabScanReport {
    let probe = run_prolab_probe();
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let disable_wpbt = read_reg_dword(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Control\Session Manager",
        "DisableWpbtExecution",
    ) == Some(1);

    let oem_injectors = probe
        .oem_injectors
        .unwrap_or_default()
        .into_iter()
        .map(|o| OemInjectorItem {
            name: o.name.unwrap_or_else(|| "Servicio OEM".to_string()),
            kind: o.kind.unwrap_or_else(|| "OEM".to_string()),
            status: o.status.unwrap_or_else(|| "Desconocido".to_string()),
            running: o.running.unwrap_or(false),
        })
        .collect();

    let raw_events = probe.events.unwrap_or_default();
    let mut whea_count = 0u32;
    let mut nv_count = 0u32;
    let mut gs_count = 0u32;
    let recent_events: Vec<StabilityEventItem> = raw_events
        .into_iter()
        .map(|e| {
            let prov = e.provider.unwrap_or_default();
            let lower = prov.to_lowercase();
            if lower.contains("whea") {
                whea_count += 1;
            } else if lower.contains("nvlddmkm") || lower == "display" {
                nv_count += 1;
            } else if lower.contains("gamingservices") || lower.contains("xbox") {
                gs_count += 1;
            }
            StabilityEventItem {
                timestamp: e.timestamp.unwrap_or_default(),
                provider: prov,
                event_id: e.event_id.unwrap_or(0),
                level: e.level.unwrap_or_else(|| "Evento".to_string()),
                summary: e.summary.unwrap_or_default(),
            }
        })
        .collect();

    let msi_devices: Vec<MsiDeviceItem> = probe
        .msi_devices
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let inst = m.pnp_instance_id.unwrap_or_default();
            let has_rb = !inst.is_empty() && has_rollback_entry(&msi_tweak_id(&inst));
            MsiDeviceItem {
                device_name: m.device_name.unwrap_or_else(|| "Dispositivo PCIe".to_string()),
                category: m.category.unwrap_or_else(|| "PCIe".to_string()),
                pnp_instance_id: inst,
                msi_supported: m.msi_supported,
                recommended: m.recommended.unwrap_or(true),
                has_rollback: has_rb,
            }
        })
        .collect();

    let mut nvme_count = 0usize;
    let mut sata_ssd_count = 0usize;
    let mut hdd_count = 0usize;
    for d in &profile.disks {
        let bus = d.bus_type.to_uppercase();
        let media = d.media_type.to_uppercase();
        if bus.contains("NVME") {
            nvme_count += 1;
        } else if media.contains("HDD") || media.contains("ROTAT") {
            hdd_count += 1;
        } else if media.contains("SSD") {
            sata_ssd_count += 1;
        }
    }

    let scheme = if profile.power_and_gaming.active_plan_guid.is_empty() {
        BALANCED_GUID
    } else {
        profile.power_and_gaming.active_plan_guid.as_str()
    };
    let hdd_spindown_ac_secs = query_powercfg_ac_value(scheme, DISK_SUBGROUP, DISK_IDLE_TIMEOUT);
    let trim_enabled = probe.trim_raw.as_deref().and_then(parse_trim_output);

    let (detected_streaming_apps, detected_cooler_displays) = detect_streaming_and_displays(&sys);
    let has_streaming = !detected_streaming_apps.is_empty();

    let hags_enabled = match read_reg_dword(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
        "HwSchMode",
    ) {
        Some(2) => Some(true),
        Some(1) => Some(false),
        _ => profile.power_and_gaming.hags_enabled,
    };

    let nv = query_nvidia_prolab();
    let gpu_name = nv
        .as_ref()
        .map(|g| g.name.clone())
        .or_else(|| profile.gpus.first().map(|g| g.name.clone()));

    let gpu_idle_power_w = nv.as_ref().and_then(|g| g.power_w);
    let gpu_util_percent = nv.as_ref().and_then(|g| g.util_percent);
    let multimonitor_idle_power_warning = profile.monitors.len() >= 2
        && gpu_idle_power_w.unwrap_or(0.0) >= 45.0
        && gpu_util_percent.unwrap_or(100) < 15;

    let (afterburner_detected, afterburner_power_polling_warning) = inspect_afterburner();
    let hags_recommendation =
        recommend_hags(gpu_name.as_deref().unwrap_or(""), has_streaming);
    let undervolt_guidance =
        build_undervolt_guidance(gpu_name.as_deref().unwrap_or(""), has_streaming);
    let sync_guidance = build_sync_guidance(profile.monitors.len(), has_streaming);

    let usb_controllers = probe
        .usb_controllers
        .unwrap_or_default()
        .into_iter()
        .map(|u| UsbControllerItem {
            name: u.name.unwrap_or_else(|| "Controladora USB".to_string()),
            manufacturer: u.manufacturer.unwrap_or_else(|| "Genérico".to_string()),
            status: u.status.unwrap_or_else(|| "OK".to_string()),
        })
        .collect();

    let file_extensions_visible = read_reg_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        "HideFileExt",
    ) == Some(0);

    let wpbt = WpbtAudit {
        disable_wpbt_execution: disable_wpbt,
        has_rollback: has_rollback_entry("prolab_wpbt_block"),
        detected_oem_injectors: oem_injectors,
    };
    let stability = StabilityEventRadar {
        window_days: 7,
        whea_error_count: whea_count,
        nvlddmkm_reset_count: nv_count,
        gaming_services_error_count: gs_count,
        recent_events,
    };
    let storage = MixedStorageAudit {
        nvme_count,
        sata_ssd_count,
        hdd_count,
        hdd_spindown_ac_secs,
        hdd_spindown_has_rollback: has_rollback_entry("prolab_hdd_spindown_off"),
        trim_enabled,
        pagefile_on_hdd: profile.power_and_gaming.pagefile_on_hdd_when_ssd_exists,
        pagefile_locations: profile.power_and_gaming.pagefile_locations.clone(),
    };
    let streaming_gpu = StreamingGpuAudit {
        detected_streaming_apps,
        detected_cooler_displays,
        hags_enabled,
        hags_has_rollback: has_rollback_entry("prolab_hags_toggle"),
        hags_recommendation,
        gpu_name,
        gpu_idle_power_w,
        gpu_power_limit_w: nv.as_ref().and_then(|g| g.power_limit_w),
        gpu_core_clock_mhz: nv.as_ref().and_then(|g| g.core_clock_mhz),
        gpu_mem_clock_mhz: nv.as_ref().and_then(|g| g.mem_clock_mhz),
        gpu_temp_c: nv.as_ref().and_then(|g| g.temp_c),
        gpu_util_percent,
        multimonitor_idle_power_warning,
        afterburner_detected,
        afterburner_power_polling_warning,
        undervolt_guidance,
        sync_guidance,
    };
    let utility_guards = UtilityGuardAudit {
        file_extensions_visible,
        ini_mode_has_rollback: has_rollback_entry("prolab_ini_editor_mode"),
        clipboard_service_ok: probe.clipboard_ok.unwrap_or(true),
        game_pass_services_ok: probe.game_pass_ok.unwrap_or(true),
    };
    let bios_ram = BiosAndRamLab {
        motherboard_vendor: profile.motherboard.manufacturer.clone(),
        motherboard_model: profile.motherboard.product.clone(),
        bios_version: profile.motherboard.bios_version.clone(),
        bios_date: profile.motherboard.bios_date.clone(),
        zen_timings_path: find_zentimings_exe(),
        saved_zen_analysis: load_saved_zentimings(),
        bios_checklist: build_bios_checklist(profile),
    };

    let usb_suspend_off = query_powercfg_ac_value(scheme, USB_SUBGROUP, USB_SELECTIVE_SUSPEND) == Some(0);
    let pcie_aspm_off = query_powercfg_ac_value(scheme, PCIE_SUBGROUP, PCIE_ASPM) == Some(0);
    let mouse_speed = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Control Panel\Mouse")
        .ok()
        .and_then(|k| k.get_value::<String, _>("MouseSpeed").ok())
        .unwrap_or_else(|| "1".to_string());
    let mouse_accel_off = mouse_speed == "0";
    let ads_widgets_off = read_reg_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        "SystemPaneSuggestionsEnabled",
    ) == Some(0);
    let has_benchmark_run = !load_benchmark_history().is_empty();

    let roadmap_ctx = RoadmapContext {
        profile,
        restore_point_count: probe.restore_point_count.unwrap_or(0),
        wpbt: &wpbt,
        stability: &stability,
        msi_devices: &msi_devices,
        storage: &storage,
        streaming_gpu: &streaming_gpu,
        utility_guards: &utility_guards,
        bios_ram: &bios_ram,
        usb_suspend_off,
        pcie_aspm_off,
        mouse_accel_off,
        ads_widgets_off,
        has_benchmark_run,
    };
    let (roadmap_score_percent, roadmap_steps) = build_roadmap_0_to_100(&roadmap_ctx);

    ProLabScanReport {
        scanned_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        is_admin,
        roadmap_score_percent,
        roadmap_steps,
        wpbt,
        stability,
        msi_devices,
        storage,
        streaming_gpu,
        usb_controllers,
        utility_guards,
        bios_ram,
    }
}

pub fn toggle_pci_msi_mode(
    pnp_instance_id: &str,
    device_name: &str,
    enable: bool,
) -> Result<String, String> {
    if !is_valid_pci_instance_id(pnp_instance_id) {
        return Err("ID de instancia PCIe inválido; operación bloqueada por seguridad.".to_string());
    }

    let tweak_id = msi_tweak_id(pnp_instance_id);
    if !enable && has_rollback_entry(&tweak_id) {
        return revert_rollback_entry(&tweak_id);
    }

    let subkey = format!(
        r"SYSTEM\CurrentControlSet\Enum\{}\Device Parameters\Interrupt Management\MessageSignaledInterruptProperties",
        pnp_instance_id.trim()
    );
    let backup = backup_reg_dword("HKLM", HKEY_LOCAL_MACHINE, &subkey, "MSISupported");
    let target_val = if enable { 1 } else { 0 };

    write_reg_dword(HKEY_LOCAL_MACHINE, &subkey, "MSISupported", target_val).map_err(|e| {
        format!(
            "{} (Cambiar Modo MSI PCIe requiere ejecutar TunigPulse como Administrador).",
            e
        )
    })?;

    record_rollback_if_absent(RollbackEntry {
        id: format!("rb_{}", tweak_id),
        tweak_id,
        tweak_name: format!("Modo MSI PCIe ({})", device_name),
        category: "Laboratorio Pro".to_string(),
        applied_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        summary: format!("{} · MSISupported = {}", pnp_instance_id, target_val),
        action: RollbackActionKind::RegistryBatch {
            items: vec![backup],
        },
    })?;

    Ok(format!(
        "Modo MSI {} para {} (MSISupported = {}). Reiniciá Windows para aplicar el cambio en el bus PCIe.",
        if enable { "activado" } else { "desactivado" },
        device_name,
        target_val
    ))
}

pub fn toggle_wpbt_block(enable: bool) -> Result<String, String> {
    const TWEAK_ID: &str = "prolab_wpbt_block";
    const SUBKEY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager";

    if !enable && has_rollback_entry(TWEAK_ID) {
        return revert_rollback_entry(TWEAK_ID);
    }

    if enable {
        let backup = backup_reg_dword("HKLM", HKEY_LOCAL_MACHINE, SUBKEY, "DisableWpbtExecution");
        write_reg_dword(HKEY_LOCAL_MACHINE, SUBKEY, "DisableWpbtExecution", 1).map_err(|e| {
            format!(
                "{} (Este cambio requiere ejecutar TunigPulse como Administrador).",
                e
            )
        })?;
        record_rollback_if_absent(RollbackEntry {
            id: format!("rb_{}", TWEAK_ID),
            tweak_id: TWEAK_ID.to_string(),
            tweak_name: "Bloqueo WPBT OEM (sin BIOS)".to_string(),
            category: "Laboratorio Pro".to_string(),
            applied_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            summary: "DisableWpbtExecution = 1 y pausa de AsusUpdateCheck".to_string(),
            action: RollbackActionKind::RegistryBatch {
                items: vec![backup],
            },
        })?;

        let _ = run_powershell(
            "if (Get-Service -Name 'AsusUpdateCheck' -ErrorAction SilentlyContinue) { Stop-Service -Name 'AsusUpdateCheck' -Force -ErrorAction SilentlyContinue; Set-Service -Name 'AsusUpdateCheck' -StartupType Disabled -ErrorAction SilentlyContinue }",
        );

        Ok("Bloqueo oficial WPBT activado (DisableWpbtExecution = 1). La motherboard no podrá inyectar Armoury Crate sin entrar a BIOS.".to_string())
    } else {
        write_reg_dword(HKEY_LOCAL_MACHINE, SUBKEY, "DisableWpbtExecution", 0)?;
        Ok("Ejecución WPBT restaurada a su comportamiento estándar.".to_string())
    }
}

pub fn toggle_hdd_spindown(profile: &SystemProfile, enable: bool) -> Result<String, String> {
    const TWEAK_ID: &str = "prolab_hdd_spindown_off";
    if profile.os.chassis == ChassisType::Laptop {
        return Err("Bloqueado en Notebook: desactivar el apagado de discos reduce la autonomía de batería.".to_string());
    }

    if !enable && has_rollback_entry(TWEAK_ID) {
        return revert_rollback_entry(TWEAK_ID);
    }

    let scheme = if profile.power_and_gaming.active_plan_guid.is_empty() {
        BALANCED_GUID.to_string()
    } else {
        profile.power_and_gaming.active_plan_guid.clone()
    };

    if enable {
        let prev = query_powercfg_ac_value(&scheme, DISK_SUBGROUP, DISK_IDLE_TIMEOUT).unwrap_or(1200);
        let out = Command::new("powercfg")
            .args([
                "/setacvalueindex",
                &scheme,
                DISK_SUBGROUP,
                DISK_IDLE_TIMEOUT,
                "0",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Error ejecutando powercfg: {}", e))?;
        if !out.status.success() {
            return Err("No se pudo ajustar el tiempo de apagado de discos en powercfg.".to_string());
        }
        let _ = Command::new("powercfg")
            .args(["/setactive", &scheme])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        record_rollback_if_absent(RollbackEntry {
            id: format!("rb_{}", TWEAK_ID),
            tweak_id: TWEAK_ID.to_string(),
            tweak_name: "Evitar Spin-Down de HDD (AC)".to_string(),
            category: "Almacenamiento Pro".to_string(),
            applied_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            summary: format!("Timeout anterior: {}s", prev),
            action: RollbackActionKind::PowerSubSetting {
                scheme_guid: scheme,
                subgroup_guid: DISK_SUBGROUP.to_string(),
                setting_guid: DISK_IDLE_TIMEOUT.to_string(),
                previous_ac_value: prev,
            },
        })?;

        Ok("Spin-down de discos mecánicos desactivado (0s en corriente AC). Evita freezes de 2-3s al despertar el HDD.".to_string())
    } else {
        let out = Command::new("powercfg")
            .args([
                "/setacvalueindex",
                &scheme,
                DISK_SUBGROUP,
                DISK_IDLE_TIMEOUT,
                "1200",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Error ejecutando powercfg: {}", e))?;
        if !out.status.success() {
            return Err("No se pudo restaurar el apagado de discos a 20 min.".to_string());
        }
        let _ = Command::new("powercfg")
            .args(["/setactive", &scheme])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        Ok("Apagado automático de discos restaurado a 20 minutos (1200s).".to_string())
    }
}

pub fn toggle_hags(enable: bool) -> Result<String, String> {
    const TWEAK_ID: &str = "prolab_hags_toggle";
    const SUBKEY: &str = r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers";

    let backup = backup_reg_dword("HKLM", HKEY_LOCAL_MACHINE, SUBKEY, "HwSchMode");
    let target_val = if enable { 2 } else { 1 };

    write_reg_dword(HKEY_LOCAL_MACHINE, SUBKEY, "HwSchMode", target_val).map_err(|e| {
        format!(
            "{} (Modificar HAGS requiere ejecutar TunigPulse como Administrador).",
            e
        )
    })?;

    record_rollback_if_absent(RollbackEntry {
        id: format!("rb_{}", TWEAK_ID),
        tweak_id: TWEAK_ID.to_string(),
        tweak_name: "Estado HAGS (GPU Scheduling)".to_string(),
        category: "GPU & Streaming".to_string(),
        applied_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        summary: format!(
            "Valor previo HwSchMode: {:?}",
            backup.previous_dword
        ),
        action: RollbackActionKind::RegistryBatch {
            items: vec![backup],
        },
    })?;

    Ok(format!(
        "HAGS configurado en {} (HwSchMode = {}). Reiniciá Windows para que el cambio entre en vigencia.",
        if enable { "ON" } else { "OFF" },
        target_val
    ))
}

pub fn toggle_ini_editor_mode(enable: bool) -> Result<String, String> {
    const TWEAK_ID: &str = "prolab_ini_editor_mode";
    const ADV_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

    if !enable && has_rollback_entry(TWEAK_ID) {
        return revert_rollback_entry(TWEAK_ID);
    }

    if enable {
        let b1 = backup_reg_dword("HKCU", HKEY_CURRENT_USER, ADV_SUBKEY, "HideFileExt");
        let b2 = backup_reg_dword("HKCU", HKEY_CURRENT_USER, ADV_SUBKEY, "Hidden");
        write_reg_dword(HKEY_CURRENT_USER, ADV_SUBKEY, "HideFileExt", 0)?;
        write_reg_dword(HKEY_CURRENT_USER, ADV_SUBKEY, "Hidden", 1)?;

        record_rollback_if_absent(RollbackEntry {
            id: format!("rb_{}", TWEAK_ID),
            tweak_id: TWEAK_ID.to_string(),
            tweak_name: "Modo Edición .ini (Extensiones & AppData)".to_string(),
            category: "Utilidades Pro".to_string(),
            applied_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            summary: "Mostrar extensiones de archivo y carpetas ocultas (AppData)".to_string(),
            action: RollbackActionKind::RegistryBatch {
                items: vec![b1, b2],
            },
        })?;

        Ok("Modo Edición .ini activado: extensiones visibles y carpetas ocultas (AppData) mostradas en el Explorador.".to_string())
    } else {
        write_reg_dword(HKEY_CURRENT_USER, ADV_SUBKEY, "HideFileExt", 1)?;
        Ok("Extensiones ocultas restauradas por defecto.".to_string())
    }
}

pub fn launch_or_open_zentimings() -> Result<String, String> {
    if let Some(exe) = find_zentimings_exe() {
        Command::new(&exe)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("No se pudo abrir ZenTimings ({}): {}", exe, e))?;
        return Ok(format!("ZenTimings lanzado desde {}", exe));
    }
    open_external_url("https://zentimings.com/")?;
    Ok("ZenTimings no estaba instalado localmente; se abrió zentimings.com para descargarlo.".to_string())
}

fn extract_first_number(text: &str) -> Option<f64> {
    let mut token = String::new();
    let mut started = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() || (ch == '.' && started) {
            token.push(ch);
            started = true;
        } else if ch == ',' && started {
            token.push('.');
        } else if started {
            break;
        }
    }
    if token.is_empty() {
        None
    } else {
        token.parse::<f64>().ok()
    }
}

fn extract_bool_toggle(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    if lower.contains("disabled") || lower.contains("off") || lower.contains("false") || lower.contains("deshabilitado") {
        Some("Disabled".to_string())
    } else if lower.contains("enabled") || lower.contains("on") || lower.contains("true") || lower.contains("habilitado") {
        Some("Enabled".to_string())
    } else {
        None
    }
}

fn extract_field_value_fragment<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let lower = line.to_lowercase();
    let pos = lower.find(key)?;
    let after = &line[pos + key.len()..];
    let next_ch = after.chars().next();
    if let Some(c) = next_ch {
        if c.is_ascii_alphanumeric() {
            return None;
        }
    }
    Some(after.trim_start_matches(|c: char| c == ':' || c == '=' || c.is_whitespace()))
}

pub fn evaluate_zentimings_raw(raw_text: &str, profile: &SystemProfile) -> Result<ZenTimingsAnalysis, String> {
    let mut mclk: Option<f64> = None;
    let mut uclk: Option<f64> = None;
    let mut fclk: Option<f64> = None;
    let mut tcl: Option<u32> = None;
    let mut trcd: Option<u32> = None;
    let mut trp: Option<u32> = None;
    let mut tras: Option<u32> = None;
    let mut trc: Option<u32> = None;
    let mut trfc: Option<u32> = None;
    let mut trefi: Option<u32> = None;
    let mut vsoc: Option<f64> = None;
    let mut vdd: Option<f64> = None;
    let mut vddq: Option<f64> = None;
    let mut gdm: Option<String> = None;
    let mut power_down: Option<String> = None;
    let mut mcr: Option<String> = None;

    for raw_line in raw_text.lines() {
        for seg in raw_line.split(['|', ';', ',']) {
            let s = seg.trim();
            if s.is_empty() {
                continue;
            }
            if let Some(frag) = extract_field_value_fragment(s, "mclk") {
                if mclk.is_none() { mclk = extract_first_number(frag); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "uclk") {
                if uclk.is_none() { uclk = extract_first_number(frag); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "fclk") {
                if fclk.is_none() { fclk = extract_first_number(frag); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "tcl") {
                if tcl.is_none() { tcl = extract_first_number(frag).map(|v| v.round() as u32); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "trcd") {
                if trcd.is_none() { trcd = extract_first_number(frag).map(|v| v.round() as u32); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "trp") {
                if trp.is_none() { trp = extract_first_number(frag).map(|v| v.round() as u32); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "tras") {
                if tras.is_none() { tras = extract_first_number(frag).map(|v| v.round() as u32); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "trc") {
                if trc.is_none() { trc = extract_first_number(frag).map(|v| v.round() as u32); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "trfc") {
                if trfc.is_none() { trfc = extract_first_number(frag).map(|v| v.round() as u32); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "trefi") {
                if trefi.is_none() { trefi = extract_first_number(frag).map(|v| v.round() as u32); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "vsoc") {
                if vsoc.is_none() { vsoc = extract_first_number(frag); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "vddq") {
                if vddq.is_none() { vddq = extract_first_number(frag); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "vdd") {
                if vdd.is_none() { vdd = extract_first_number(frag); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "gdm") {
                if gdm.is_none() { gdm = extract_bool_toggle(frag); }
            } else if let Some(frag) = extract_field_value_fragment(s, "gear down") {
                if gdm.is_none() { gdm = extract_bool_toggle(frag); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "powerdown") {
                if power_down.is_none() { power_down = extract_bool_toggle(frag); }
            } else if let Some(frag) = extract_field_value_fragment(s, "power down") {
                if power_down.is_none() { power_down = extract_bool_toggle(frag); }
            }
            if let Some(frag) = extract_field_value_fragment(s, "mcr") {
                if mcr.is_none() { mcr = extract_bool_toggle(frag); }
            } else if let Some(frag) = extract_field_value_fragment(s, "memory context restore") {
                if mcr.is_none() { mcr = extract_bool_toggle(frag); }
            }
        }
    }

    let parsed_count = [
        mclk.is_some(),
        uclk.is_some(),
        fclk.is_some(),
        tcl.is_some(),
        trcd.is_some(),
        trp.is_some(),
        tras.is_some(),
        trc.is_some(),
        trfc.is_some(),
        trefi.is_some(),
        vsoc.is_some(),
        vdd.is_some(),
        vddq.is_some(),
        gdm.is_some(),
        power_down.is_some(),
        mcr.is_some(),
    ]
    .into_iter()
    .filter(|b| *b)
    .count();

    if parsed_count < 2 {
        return Err("No se reconocieron suficientes parámetros de ZenTimings (ingresá al menos MCLK/UCLK, timings como tCL/tREFI o VSOC).".to_string());
    }

    let mut findings = Vec::new();
    let mut ratio_mode = "Sin datos MCLK/UCLK".to_string();

    if let (Some(m), Some(u)) = (mclk, uclk) {
        if (m - u).abs() <= 5.0 {
            ratio_mode = "1:1 (UCLK = MCLK)".to_string();
            findings.push(ZenTimingFinding {
                severity: "optimal".to_string(),
                title: format!("Sincronía 1:1 óptima ({:.0} MHz MCLK / {:.0} MHz UCLK)", m, u),
                detail: "El controlador de memoria corre a velocidad completa sin divisor 1:2, minimizando la latencia de acceso en juegos.".to_string(),
            });
        } else if ((m / 2.0) - u).abs() <= 15.0 {
            ratio_mode = "1:2 (UCLK = MCLK/2)".to_string();
            findings.push(ZenTimingFinding {
                severity: "warning".to_string(),
                title: format!("Divisor 1:2 detectado ({:.0} MHz MCLK vs {:.0} MHz UCLK)", m, u),
                detail: "En Ryzen AM5 DDR5, pasar de 1:1 a 1:2 penaliza la latencia de memoria salvo que escales muy por encima de 7600-8000 MT/s. Para gaming suele rendir mejor 6000-6400 MT/s en 1:1.".to_string(),
            });
        } else {
            ratio_mode = format!("Custom ({:.0}:{:.0})", m, u);
            findings.push(ZenTimingFinding {
                severity: "info".to_string(),
                title: format!("Relación MCLK/UCLK detectada ({:.0} / {:.0} MHz)", m, u),
                detail: "Verificá manualmente la relación en BIOS (en AM5 se recomienda UCLK=MCLK en DDR5-6000/6200).".to_string(),
            });
        }
    }

    if let Some(v) = vsoc {
        if v > 1.30 {
            findings.push(ZenTimingFinding {
                severity: "critical".to_string(),
                title: format!("VSOC elevado ({:.3} V > 1.30 V)", v),
                detail: "En plataformas AMD AM5 (Ryzen 7000/9000), superar 1.30 V en VSOC está fuera del límite seguro recomendado por AMD. Bajalo a <= 1.25–1.30 V en BIOS.".to_string(),
            });
        } else if v > 1.25 {
            findings.push(ZenTimingFinding {
                severity: "info".to_string(),
                title: format!("VSOC dentro del tope seguro ({:.3} V)", v),
                detail: "Está debajo del límite de 1.30 V, aunque para 6000 MT/s 1:1 muchos chips logran estabilidad con 1.15–1.25 V reduciendo calor en el IOD.".to_string(),
            });
        } else {
            findings.push(ZenTimingFinding {
                severity: "optimal".to_string(),
                title: format!("VSOC saludable y eficiente ({:.3} V)", v),
                detail: "Mantiene buen margen térmico y eléctrico en el controlador de memoria de Ryzen.".to_string(),
            });
        }
    }

    let has_high_tdp_gpu = profile.gpus.iter().any(|g| {
        let u = g.name.to_uppercase();
        u.contains("3090") || u.contains("4090") || u.contains("5090") || u.contains("3080") || u.contains("7900")
    });

    if let Some(val) = trefi {
        if val >= 50000 {
            if has_high_tdp_gpu {
                findings.push(ZenTimingFinding {
                    severity: "warning".to_string(),
                    title: format!("tREFI muy agresivo ({}) con GPU de alto consumo", val),
                    detail: "Valores >= 50000 vuelven sensible a DDR5 si el calor de tu GPU eleva los DIMMs arriba de 50-55 °C. Validá estabilidad con carga simultánea de GPU o ajustá alrededor de 35000-45000.".to_string(),
                });
            } else {
                findings.push(ZenTimingFinding {
                    severity: "info".to_string(),
                    title: format!("tREFI agresivo ({})", val),
                    detail: "Excelente ganancia de ancho de banda/latencia; asegurate de que los módulos no superen ~55 °C en sesiones largas de gaming.".to_string(),
                });
            }
        } else if (32000..=45000).contains(&val) {
            findings.push(ZenTimingFinding {
                severity: "optimal".to_string(),
                title: format!("tREFI en punto dulce térmico/rendimiento ({})", val),
                detail: "Captura casi toda la mejora de latencia de tREFI manteniendo alto margen de estabilidad incluso con aire caliente de GPU en el gabinete.".to_string(),
            });
        } else if val < 20000 {
            findings.push(ZenTimingFinding {
                severity: "info".to_string(),
                title: format!("tREFI conservador / stock ({})", val),
                detail: "Valor de fábrica EXPO/JEDEC. Si ya tenés los timings optimizados es seguro dejarlo así o subirlo gradualmente si buscás exprimir latencia.".to_string(),
            });
        }
    }

    if mcr.as_deref() == Some("Enabled") && power_down.as_deref() == Some("Disabled") {
        findings.push(ZenTimingFinding {
            severity: "warning".to_string(),
            title: "Combinación riesgosa en AM5: MCR Enabled + PowerDown Disabled".to_string(),
            detail: "En placas AM5 DDR5, activar Memory Context Restore con PowerDown Enable desactivado es una causa clásica de BSODs aleatorios al arrancar o salir de reposo. Igualalos (ambos Enabled o ambos Disabled).".to_string(),
        });
    }

    if let Some(f) = fclk {
        if (2000.0..=2200.0).contains(&f) {
            findings.push(ZenTimingFinding {
                severity: "optimal".to_string(),
                title: format!("Infinity Fabric (FCLK) en rango óptimo ({:.0} MHz)", f),
                detail: "Excelente frecuencia de Infinity Fabric para Ryzen 7000/9000 sin pérdida por corrección de errores.".to_string(),
            });
        }
    }

    Ok(ZenTimingsAnalysis {
        analyzed_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        mclk_mhz: mclk,
        uclk_mhz: uclk,
        fclk_mhz: fclk,
        ratio_mode,
        tcl,
        trcd,
        trp,
        tras,
        trc,
        trfc,
        trefi,
        vsoc_v: vsoc,
        vdd_v: vdd,
        vddq_v: vddq,
        gdm,
        power_down,
        mcr,
        findings,
    })
}

pub fn parse_and_evaluate_zentimings(
    raw_text: &str,
    profile: &SystemProfile,
) -> Result<ZenTimingsAnalysis, String> {
    let analysis = evaluate_zentimings_raw(raw_text, profile)?;
    save_zentimings_analysis(&analysis)?;
    Ok(analysis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        CpuArchClass, CpuProfile, GpuInfo, MotherboardProfile, OsProfile, PowerAndGamingConfig,
        RamProfile,
    };

    fn test_profile(gpu_name: &str) -> SystemProfile {
        SystemProfile {
            scanned_at: "2026-12-04 12:00:00".to_string(),
            cpu: CpuProfile {
                name: "AMD Ryzen 7 9800X3D".to_string(),
                vendor: CpuVendor::Amd,
                arch_class: CpuArchClass::AmdRyzenX3D,
                physical_cores: 8,
                logical_cores: 16,
                base_clock_mhz: 4700,
                socket: "AM5".to_string(),
                l2_cache_kb: 8192,
                l3_cache_kb: 98304,
                virtualization_enabled: Some(true),
                amd_chipset_driver_ok: Some(true),
                amd_3dvcache_service_running: Some(true),
            },
            motherboard: MotherboardProfile {
                manufacturer: "ASUS".to_string(),
                product: "TUF GAMING B650-PLUS".to_string(),
                bios_vendor: "AMI".to_string(),
                bios_version: "3057".to_string(),
                bios_date: "2025-10-01".to_string(),
                secure_boot_enabled: Some(true),
                tpm_present: Some(true),
            },
            ram: RamProfile {
                total_gb: 32.0,
                module_count: 2,
                total_slots: 4,
                memory_type: "DDR5".to_string(),
                configured_speed_mhz: 6000,
                rated_speed_mhz: 6000,
                channel_mode: "Dual-Channel".to_string(),
                suspected_wrong_slots: false,
                suspected_no_xmp: false,
                modules: vec![],
            },
            gpus: vec![GpuInfo {
                name: gpu_name.to_string(),
                vram_gb: 24.0,
                driver_version: "566.14".to_string(),
                driver_date: "2025-11-01".to_string(),
                rebar_enabled: Some(true),
                pcie_link_info: None,
            }],
            disks: vec![],
            monitors: vec![],
            audio_devices: vec![],
            power_and_gaming: PowerAndGamingConfig {
                active_plan_guid: BALANCED_GUID.to_string(),
                active_plan_name: "Equilibrado".to_string(),
                plan_kind: "Balanced".to_string(),
                game_mode_enabled: true,
                game_dvr_background_recording: false,
                hags_enabled: Some(false),
                vbs_enabled: Some(false),
                pagefile_on_hdd_when_ssd_exists: false,
                pagefile_locations: vec![],
                startup_app_count: 3,
            },
            os: OsProfile {
                os_name: "Windows".to_string(),
                os_version: "Windows 11 Pro".to_string(),
                build_number: "26100".to_string(),
                hostname: "GAMING-RIG".to_string(),
                uptime_hours: 1.0,
                chassis: ChassisType::Desktop,
                minidumps: vec![],
            },
        }
    }

    #[test]
    fn zentimings_parser_evaluates_optimal_am5_1to1_40k() {
        let profile = test_profile("ZOTAC GAMING GeForce RTX 3090 Trinity");
        let raw = "MCLK: 3000 MHz | UCLK: 3000 MHz | FCLK: 2000 MHz\ntCL=30, tRCD=38, tRP=38, tRAS=76, tRC=114, tRFC=500, tREFI=40000\nVSOC=1.24V | VDD=1.35V | VDDQ=1.35V\nGDM=Disabled | PowerDown=Disabled | MCR=Disabled";
        let res = evaluate_zentimings_raw(raw, &profile).expect("should parse valid zentimings");
        assert_eq!(res.ratio_mode, "1:1 (UCLK = MCLK)");
        assert_eq!(res.trefi, Some(40000));
        assert_eq!(res.tcl, Some(30));
        assert!(res.findings.iter().any(|f| f.severity == "optimal" && f.title.contains("1:1")));
        assert!(res.findings.iter().any(|f| f.severity == "optimal" && f.title.contains("40000")));
        assert!(res.findings.iter().any(|f| f.severity == "optimal" && f.title.contains("VSOC")));
        assert!(!res.findings.iter().any(|f| f.severity == "critical" || f.severity == "warning"));
    }

    #[test]
    fn zentimings_parser_flags_dangerous_vsoc_1to2_and_hot_trefi_on_3090() {
        let profile = test_profile("NVIDIA GeForce RTX 3090");
        let raw = "MCLK: 3200 | UCLK: 1600 | tREFI: 65535 | VSOC: 1.34";
        let res = evaluate_zentimings_raw(raw, &profile).expect("should parse");
        assert_eq!(res.ratio_mode, "1:2 (UCLK = MCLK/2)");
        assert!(res.findings.iter().any(|f| f.severity == "critical" && f.title.contains("VSOC")));
        assert!(res.findings.iter().any(|f| f.severity == "warning" && f.title.contains("1:2")));
        assert!(res.findings.iter().any(|f| f.severity == "warning" && f.title.contains("tREFI")));
    }

    #[test]
    fn zentimings_parser_warns_mcr_on_powerdown_off() {
        let profile = test_profile("NVIDIA GeForce RTX 3090");
        let raw = "MCLK: 3000\nUCLK: 3000\nMCR: Enabled\nPowerDown: Disabled";
        let res = evaluate_zentimings_raw(raw, &profile).expect("should parse");
        assert!(res.findings.iter().any(|f| f.severity == "warning" && f.title.contains("MCR")));
    }

    #[test]
    fn hags_recommendation_prefers_off_for_ampere_streaming() {
        let rec = recommend_hags("NVIDIA GeForce RTX 3090", true);
        assert!(rec.contains("HAGS OFF"));
        let rec40 = recommend_hags("NVIDIA GeForce RTX 4080", false);
        assert!(rec40.contains("HAGS ON"));
    }

    #[test]
    fn parse_trim_output_detects_enabled_and_disabled() {
        assert_eq!(
            parse_trim_output("NTFS DisableDeleteNotify = 0  (Deshabilitado)\r\nReFS DisableDeleteNotify = 0"),
            Some(true)
        );
        assert_eq!(
            parse_trim_output("NTFS DisableDeleteNotify = 1  (Enabled)"),
            Some(false)
        );
        assert_eq!(parse_trim_output("unrelated output"), None);
    }

    #[test]
    fn pci_instance_id_validator_rejects_traversal_and_non_pci() {
        assert!(is_valid_pci_instance_id(r"PCI\VEN_10DE&DEV_2204&SUBSYS_1234&REV_A1\4&1234ABCD&0&0008"));
        assert!(!is_valid_pci_instance_id(r"USB\VID_046D&PID_C539\5&1234"));
        assert!(!is_valid_pci_instance_id(r"PCI\VEN_10DE\..\BAD"));
        assert!(!is_valid_pci_instance_id("PCI\\VEN_10DE;whoami"));
    }

    #[test]
    fn roadmap_builder_computes_progress_and_flags_pending_items() {
        let profile = test_profile("ZOTAC GAMING GeForce RTX 3090 Trinity");
        let wpbt = WpbtAudit {
            disable_wpbt_execution: true,
            has_rollback: true,
            detected_oem_injectors: vec![],
        };
        let stability = StabilityEventRadar {
            window_days: 7,
            whea_error_count: 0,
            nvlddmkm_reset_count: 0,
            gaming_services_error_count: 0,
            recent_events: vec![],
        };
        let msi_devices = vec![MsiDeviceItem {
            device_name: "NVIDIA RTX 3090".to_string(),
            category: "GPU".to_string(),
            pnp_instance_id: r"PCI\VEN_10DE&DEV_2204\4&123".to_string(),
            msi_supported: Some(false),
            recommended: true,
            has_rollback: false,
        }];
        let storage = MixedStorageAudit {
            nvme_count: 2,
            sata_ssd_count: 1,
            hdd_count: 1,
            hdd_spindown_ac_secs: Some(1200),
            hdd_spindown_has_rollback: false,
            trim_enabled: Some(true),
            pagefile_on_hdd: false,
            pagefile_locations: vec![r"C:\pagefile.sys".to_string()],
        };
        let streaming_gpu = StreamingGpuAudit {
            detected_streaming_apps: vec!["Meld Studio (Activo)".to_string()],
            detected_cooler_displays: vec!["Thermalright TRCC (Activo)".to_string()],
            hags_enabled: Some(false),
            hags_has_rollback: false,
            hags_recommendation: "HAGS OFF".to_string(),
            gpu_name: Some("NVIDIA GeForce RTX 3090".to_string()),
            gpu_idle_power_w: Some(25.0),
            gpu_power_limit_w: Some(350.0),
            gpu_core_clock_mhz: Some(210),
            gpu_mem_clock_mhz: Some(405),
            gpu_temp_c: Some(40.0),
            gpu_util_percent: Some(2),
            multimonitor_idle_power_warning: false,
            afterburner_detected: true,
            afterburner_power_polling_warning: false,
            undervolt_guidance: None,
            sync_guidance: "Sync".to_string(),
        };
        let utility_guards = UtilityGuardAudit {
            file_extensions_visible: true,
            ini_mode_has_rollback: true,
            clipboard_service_ok: true,
            game_pass_services_ok: true,
        };
        let bios_ram = BiosAndRamLab {
            motherboard_vendor: "ASUS".to_string(),
            motherboard_model: "B650".to_string(),
            bios_version: "3057".to_string(),
            bios_date: "2025-10-01".to_string(),
            zen_timings_path: None,
            saved_zen_analysis: None,
            bios_checklist: vec![],
        };

        let ctx = RoadmapContext {
            profile: &profile,
            restore_point_count: 0,
            wpbt: &wpbt,
            stability: &stability,
            msi_devices: &msi_devices,
            storage: &storage,
            streaming_gpu: &streaming_gpu,
            utility_guards: &utility_guards,
            bios_ram: &bios_ram,
            usb_suspend_off: true,
            pcie_aspm_off: true,
            mouse_accel_off: true,
            ads_widgets_off: true,
            has_benchmark_run: true,
        };
        let (score, steps) = build_roadmap_0_to_100(&ctx);
        assert_eq!(steps.len(), 10);
        assert_eq!(score, 70);
        assert_eq!(steps.iter().find(|s| s.id == "step_restore_point").unwrap().status, "attention");
        assert_eq!(steps.iter().find(|s| s.id == "step_pcie_msi").unwrap().status, "attention");
        assert_eq!(steps.iter().find(|s| s.id == "step_mixed_storage").unwrap().status, "attention");
    }
}

use crate::powershell::run_powershell;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Instant;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashEventEntry {
    pub timestamp: String,
    pub category: String,
    pub severity: String,
    pub source: String,
    pub summary: String,
    pub guidance: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrokenDeviceEntry {
    pub name: String,
    pub pnp_class: String,
    pub error_code: u32,
    pub error_description: String,
    pub is_manual_disable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashDoctorReport {
    pub scanned_at: String,
    pub stability_status: String,
    pub gpu_tdr_count: usize,
    pub whea_count: usize,
    pub kernel_power_count: usize,
    pub app_crash_count: usize,
    pub events: Vec<CrashEventEntry>,
    pub broken_devices: Vec<BrokenDeviceEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairCommandResult {
    pub action: String,
    pub success: bool,
    pub exit_code: i32,
    pub duration_secs: u64,
    pub summary: String,
    pub output_log: String,
}

pub fn is_running_as_admin() -> bool {
    if let Ok(out) = Command::new("fltmc.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        if out.status.success() {
            return true;
        }
    }
    run_powershell(
        "([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)",
    )
    .map(|s| s.eq_ignore_ascii_case("True"))
    .unwrap_or(false)
}

pub fn relaunch_as_admin(app: &tauri::AppHandle) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("No se pudo ubicar el ejecutable actual: {}", e))?;
    let escaped = exe.to_string_lossy().replace('\'', "''");
    run_powershell(&format!(
        "Start-Process -FilePath '{}' -Verb RunAs",
        escaped
    ))?;
    app.exit(0);
    Ok(())
}

pub fn decode_windows_console_output(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }

    let has_bom = bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE;
    let odd_zero_count = bytes
        .iter()
        .skip(1)
        .step_by(2)
        .filter(|&&b| b == 0)
        .count();
    let odd_total = (bytes.len() / 2).max(1);
    let looks_utf16le = has_bom || (bytes.len() >= 6 && (odd_zero_count * 100 / odd_total) > 30);

    if looks_utf16le {
        let slice = if has_bom { &bytes[2..] } else { bytes };
        let u16s: Vec<u16> = slice
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s)
            .replace('\0', "")
            .replace('\r', "");
    }

    String::from_utf8_lossy(bytes)
        .replace('\0', "")
        .replace('\r', "")
}

pub fn is_ignored_phantom_pnp_code(code: u32) -> bool {
    // 0 = OK, 24 = Device not present (e.g. unplugged ACPI PS/2 port), 45 = Phantom / disconnected USB
    matches!(code, 0 | 24 | 45)
}

pub fn describe_pnp_error_code(code: u32) -> (&'static str, bool) {
    match code {
        22 => ("Deshabilitado manualmente por el usuario", true),
        28 => ("Driver no instalado (falta controlador oficial)", false),
        43 => ("El dispositivo reportó un fallo de hardware o driver (Code 43)", false),
        10 => ("No se pudo iniciar el dispositivo (Code 10)", false),
        31 => ("Windows no puede cargar los drivers requeridos (Code 31)", false),
        12 => ("Conflicto de recursos libres (Code 12)", false),
        _ => ("Error de dispositivo/driver en Administrador de Dispositivos", false),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsCrashProbe {
    events: Option<Vec<PsRawEvent>>,
    devices: Option<Vec<PsBrokenDev>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsRawEvent {
    timestamp: Option<String>,
    id: Option<u32>,
    provider: Option<String>,
    message: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsBrokenDev {
    name: Option<String>,
    pnp_class: Option<String>,
    error_code: Option<u32>,
}

pub fn scan_crash_doctor() -> Result<CrashDoctorReport, String> {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$since = (Get-Date).AddDays(-14)
$collected = @()

$sysEvents = Get-WinEvent -FilterHashtable @{LogName='System'; Id=4101,18,19,41; StartTime=$since} -MaxEvents 30
foreach ($e in $sysEvents) {
    $collected += [PSCustomObject]@{
        timestamp = $e.TimeCreated.ToString('yyyy-MM-dd HH:mm')
        id = [uint32]$e.Id
        provider = "$($e.ProviderName)"
        message = (("$($e.Message)" -replace "\s+", " ").Trim())
    }
}

$appEvents = Get-WinEvent -FilterHashtable @{LogName='Application'; Id=1000; ProviderName='Application Error'; StartTime=$since} -MaxEvents 12
foreach ($e in $appEvents) {
    $collected += [PSCustomObject]@{
        timestamp = $e.TimeCreated.ToString('yyyy-MM-dd HH:mm')
        id = [uint32]$e.Id
        provider = "$($e.ProviderName)"
        message = (("$($e.Message)" -replace "\s+", " ").Trim())
    }
}

$devs = @(Get-CimInstance Win32_PnPEntity | Where-Object { $_.ConfigManagerErrorCode -ne 0 } | ForEach-Object {
    [PSCustomObject]@{
        name = if ($_.Name) { "$($_.Name)" } else { "Dispositivo desconocido" }
        pnpClass = if ($_.PNPClass) { "$($_.PNPClass)" } else { "Sistema" }
        errorCode = [uint32]$_.ConfigManagerErrorCode
    }
})

[PSCustomObject]@{
    events = @($collected)
    devices = $devs
} | ConvertTo-Json -Depth 5 -Compress
"#;

    let raw = run_powershell(script)?;
    let probe: PsCrashProbe = serde_json::from_str(&raw)
        .map_err(|e| format!("Error parseando diagnóstico de crashes: {}", e))?;

    let mut gpu_tdr_count = 0usize;
    let mut whea_count = 0usize;
    let mut kernel_power_count = 0usize;
    let mut app_crash_count = 0usize;
    let mut events = Vec::new();

    for ev in probe.events.unwrap_or_default() {
        let id = ev.id.unwrap_or(0);
        let msg = ev.message.unwrap_or_default();
        let msg_lower = msg.to_lowercase();
        let provider = ev.provider.unwrap_or_default();
        let timestamp = ev.timestamp.unwrap_or_default();

        match id {
            4101 => {
                gpu_tdr_count += 1;
                let driver_hint = if msg_lower.contains("nvlddmkm") {
                    "NVIDIA (nvlddmkm)"
                } else if msg_lower.contains("amdkmdag") || msg_lower.contains("amdwddmg") {
                    "AMD Radeon (amdkmdag)"
                } else {
                    "Driver de Video"
                };
                events.push(CrashEventEntry {
                    timestamp,
                    category: "GPU Driver (TDR)".to_string(),
                    severity: "warning".to_string(),
                    source: provider,
                    summary: format!("El controlador gráfico {} dejó de responder y Windows lo recuperó.", driver_hint),
                    guidance: "Si pasó jugando, revisá overclock/undervolt de GPU, temperaturas o probá reinstalar driver limpio con DDU.".to_string(),
                });
            }
            18 | 19 => {
                if provider.to_lowercase().contains("whea") {
                    whea_count += 1;
                    events.push(CrashEventEntry {
                        timestamp,
                        category: "Hardware (WHEA)".to_string(),
                        severity: "critical".to_string(),
                        source: provider,
                        summary: format!("Error de hardware WHEA (ID {}): {}", id, msg.chars().take(130).collect::<String>()),
                        guidance: "Suele indicar inestabilidad de RAM (XMP/EXPO), Curve Optimizer agresivo o voltaje insuficiente de CPU/SoC.".to_string(),
                    });
                }
            }
            41 => {
                if provider.to_lowercase().contains("kernel-power") {
                    kernel_power_count += 1;
                    events.push(CrashEventEntry {
                        timestamp,
                        category: "Apagón / BSOD (Kernel-Power)".to_string(),
                        severity: "critical".to_string(),
                        source: provider,
                        summary: "El sistema se reinició sin apagarse limpiamente (corte de luz, botón reset o BSOD brusco).".to_string(),
                        guidance: "Si no hubo corte de luz, revisá Minidumps BSOD, fuente de alimentación y temperaturas bajo carga.".to_string(),
                    });
                }
            }
            1000 => {
                app_crash_count += 1;
                let exe_hint = msg
                    .split_whitespace()
                    .find(|w| w.to_lowercase().contains(".exe"))
                    .unwrap_or("Aplicación")
                    .trim_matches(|c: char| c == ',' || c == ':')
                    .to_string();
                events.push(CrashEventEntry {
                    timestamp,
                    category: "Crash de App / Juego".to_string(),
                    severity: "info".to_string(),
                    source: provider,
                    summary: format!("Cierre inesperado en {}: {}", exe_hint, msg.chars().take(130).collect::<String>()),
                    guidance: "Verificá integridad de archivos del juego, overlays activos o actualizá Visual C++ Redistributable.".to_string(),
                });
            }
            _ => {}
        }
    }

    let broken_devices: Vec<BrokenDeviceEntry> = probe
        .devices
        .unwrap_or_default()
        .into_iter()
        .filter(|d| !is_ignored_phantom_pnp_code(d.error_code.unwrap_or(0)))
        .map(|d| {
            let code = d.error_code.unwrap_or(0);
            let (desc, is_manual) = describe_pnp_error_code(code);
            BrokenDeviceEntry {
                name: d.name.unwrap_or_else(|| "Dispositivo".to_string()),
                pnp_class: d.pnp_class.unwrap_or_else(|| "Sistema".to_string()),
                error_code: code,
                error_description: desc.to_string(),
                is_manual_disable: is_manual,
            }
        })
        .collect();

    let real_device_errors = broken_devices.iter().filter(|d| !d.is_manual_disable).count();
    let stability_status = if whea_count > 0 || kernel_power_count > 1 || real_device_errors > 0 {
        "Inestable".to_string()
    } else if gpu_tdr_count > 0 || kernel_power_count == 1 || app_crash_count >= 3 {
        "Atención".to_string()
    } else {
        "Estable".to_string()
    };

    Ok(CrashDoctorReport {
        scanned_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        stability_status,
        gpu_tdr_count,
        whea_count,
        kernel_power_count,
        app_crash_count,
        events,
        broken_devices,
    })
}

pub fn run_windows_repair(action: &str) -> Result<RepairCommandResult, String> {
    if !is_running_as_admin() {
        return Err("Esta herramienta requiere ejecutar TunigPulse como Administrador.".to_string());
    }

    let started = Instant::now();
    let (program, args): (&str, Vec<&str>) = match action {
        "dism_check" => ("DISM.exe", vec!["/Online", "/Cleanup-Image", "/CheckHealth"]),
        "dism_restore" => ("DISM.exe", vec!["/Online", "/Cleanup-Image", "/RestoreHealth"]),
        "sfc_scan" => ("sfc.exe", vec!["/scannow"]),
        _ => return Err(format!("Acción de reparación no permitida: {}", action)),
    };

    let output = Command::new(program)
        .args(&args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("No se pudo ejecutar {}: {}", program, e))?;

    let decoded_stdout = decode_windows_console_output(&output.stdout);
    let decoded_stderr = decode_windows_console_output(&output.stderr);
    let combined = if decoded_stderr.trim().is_empty() {
        decoded_stdout
    } else {
        format!("{}\n{}", decoded_stdout, decoded_stderr)
    };

    let lines: Vec<&str> = combined
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();

    let tail_start = lines.len().saturating_sub(40);
    let output_log = lines[tail_start..].join("\n");
    let summary = lines
        .last()
        .map(|s| (*s).to_string())
        .unwrap_or_else(|| "Comando finalizado.".to_string());

    Ok(RepairCommandResult {
        action: action.to_string(),
        success: output.status.success(),
        exit_code: output.status.code().unwrap_or(-1),
        duration_secs: started.elapsed().as_secs(),
        summary,
        output_log,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_windows_console_output_handles_utf16le_from_sfc() {
        let text = "Protección de recursos de Windows no encontró ninguna infracción.";
        let mut bytes: Vec<u8> = vec![0xFF, 0xFE];
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        let decoded = decode_windows_console_output(&bytes);
        assert_eq!(decoded, text);
    }

    #[test]
    fn pnp_error_code_translation_handles_manual_disable_and_errors() {
        let (desc22, manual22) = describe_pnp_error_code(22);
        assert!(manual22);
        assert!(desc22.contains("manualmente"));

        let (desc28, manual28) = describe_pnp_error_code(28);
        assert!(!manual28);
        assert!(desc28.contains("Driver"));
    }

    #[test]
    fn phantom_pnp_codes_24_and_45_are_ignored() {
        assert!(is_ignored_phantom_pnp_code(0));
        assert!(is_ignored_phantom_pnp_code(24));
        assert!(is_ignored_phantom_pnp_code(45));
        assert!(!is_ignored_phantom_pnp_code(22));
        assert!(!is_ignored_phantom_pnp_code(28));
        assert!(!is_ignored_phantom_pnp_code(43));
    }
}

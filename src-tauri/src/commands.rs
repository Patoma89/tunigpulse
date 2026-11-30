use crate::audit::evaluate_audit;
use crate::cleaner::{
    self, CleanExecutionResult, CleanScanSummary, DismCleanupResult, SpaceRadarResult,
};
use crate::debloat::{
    self, DebloatActionResult, DebloatScanState, EssentialAppItem, EssentialInstallResult,
    WingetUpgradeItem, WingetUpgradeResult,
};
use crate::drivers::{
    self, DriverAuditSummary, DriverBackupResult, DriverStatus, WindowsUpdateDriverItem,
};
use crate::gaming::{self, GamingBoostState, StartupItem};
use crate::hardware::collect_system_profile;
use crate::maintenance::{self, CrashDoctorReport, RepairCommandResult};
use crate::models::{ChassisType, LiveTelemetry, SystemAuditResponse, TopProcessInfo};
use crate::network::{
    self, DnsBenchmarkResult, LivePingSample, NetworkAuditState, PingTestReport,
};
use crate::powershell::run_powershell;
use crate::security::{self, SecurityCenterState};
use crate::thermals::{self, ThermalSnapshot};
use crate::tweaks::{self, TweakActionResult, TweakItem};
use crate::updater::{self, AppUpdateInfo};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use sysinfo::{Networks, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::State;

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub struct AppState {
    pub sys: Mutex<System>,
    pub networks: Mutex<Networks>,
    pub last_net_sample: Mutex<Instant>,
    pub cached_audit: Mutex<Option<SystemAuditResponse>>,
    pub last_gpu_poll: Mutex<(Instant, Option<(i32, u32)>)>,
    pub recovered_boost_notice: Mutex<Option<String>>,
    pub last_wmi_thermal_poll: Mutex<(Instant, Option<ThermalSnapshot>)>,
    pub is_admin: bool,
}

impl AppState {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_cpu_all();
        let networks = Networks::new_with_refreshed_list();
        let recovered_notice = gaming::recover_dirty_boost_session_on_startup();
        let is_admin = maintenance::is_running_as_admin();
        Self {
            sys: Mutex::new(sys),
            networks: Mutex::new(networks),
            last_net_sample: Mutex::new(Instant::now()),
            cached_audit: Mutex::new(None),
            last_gpu_poll: Mutex::new((
                Instant::now() - Duration::from_secs(30),
                None,
            )),
            recovered_boost_notice: Mutex::new(recovered_notice),
            last_wmi_thermal_poll: Mutex::new((
                Instant::now() - Duration::from_secs(30),
                None,
            )),
            is_admin,
        }
    }
}

fn poll_nvidia_smi_cached(state: &AppState) -> Option<(i32, u32)> {
    let mut guard = state.last_gpu_poll.lock().ok()?;
    if guard.0.elapsed() < Duration::from_secs(4) {
        return guard.1;
    }

    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=temperature.gpu,utilization.gpu",
            "--format=csv,noheader,nounits",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let parsed = match output {
        Ok(out) if out.status.success() => {
            let line = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
            if parts.len() >= 2 {
                let temp = parts[0].parse::<i32>().ok();
                let util = parts[1].parse::<u32>().ok();
                match (temp, util) {
                    (Some(t), Some(u)) => Some((t, u)),
                    _ => None,
                }
            } else {
                None
            }
        }
        _ => None,
    };

    *guard = (Instant::now(), parsed);
    parsed
}

#[tauri::command]
pub async fn get_system_audit(
    force_refresh: bool,
    state: State<'_, AppState>,
) -> Result<SystemAuditResponse, String> {
    if !force_refresh {
        if let Ok(guard) = state.cached_audit.lock() {
            if let Some(cached) = guard.as_ref() {
                return Ok(cached.clone());
            }
        }
    }

    let is_admin = state.is_admin;
    let response = tokio::task::spawn_blocking(move || -> Result<SystemAuditResponse, String> {
        let profile = collect_system_profile()?;
        let (findings, health_score) = evaluate_audit(&profile);
        let baseline = security::ensure_or_load_baseline(&profile, &findings, health_score);
        Ok(SystemAuditResponse {
            profile,
            findings,
            health_score,
            baseline,
            is_admin,
        })
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))??;

    if let Ok(mut guard) = state.cached_audit.lock() {
        *guard = Some(response.clone());
    }

    Ok(response)
}

#[tauri::command]
pub fn get_live_telemetry(state: State<'_, AppState>) -> Result<LiveTelemetry, String> {
    let mut sys = state
        .sys
        .lock()
        .map_err(|_| "System mutex poisoned".to_string())?;
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu().with_memory(),
    );

    let cpu_usage_percent = (sys.global_cpu_usage() * 10.0).round() / 10.0;
    let ram_total_gb = (sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;
    let ram_used_gb = (sys.used_memory() as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;
    let ram_usage_percent = if sys.total_memory() > 0 {
        ((sys.used_memory() as f64 / sys.total_memory() as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };

    let cpu_cores = sys.cpus().len().max(1) as f32;
    let mut procs: Vec<TopProcessInfo> = sys
        .processes()
        .iter()
        .filter(|(_, p)| p.pid().as_u32() > 4)
        .map(|(pid, p)| TopProcessInfo {
            name: p.name().to_string_lossy().to_string(),
            pid: pid.as_u32(),
            cpu_percent: ((p.cpu_usage() / cpu_cores) * 10.0).round() / 10.0,
            memory_mb: (p.memory() as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0,
        })
        .collect();

    procs.sort_by(|a, b| {
        b.cpu_percent
            .partial_cmp(&a.cpu_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.memory_mb
                    .partial_cmp(&a.memory_mb)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    procs.truncate(5);

    drop(sys);

    let (net_rx_kbps, net_tx_kbps) = {
        let mut nets = state
            .networks
            .lock()
            .map_err(|_| "Networks mutex poisoned".to_string())?;
        let mut last_t = state
            .last_net_sample
            .lock()
            .map_err(|_| "Net time mutex poisoned".to_string())?;

        nets.refresh(true);
        let elapsed = last_t.elapsed().as_secs_f64().max(0.25);
        *last_t = Instant::now();

        let mut rx_bytes = 0u64;
        let mut tx_bytes = 0u64;
        for (_name, data) in nets.iter() {
            rx_bytes += data.received();
            tx_bytes += data.transmitted();
        }
        (
            ((rx_bytes as f64 / 1024.0) / elapsed * 10.0).round() / 10.0,
            ((tx_bytes as f64 / 1024.0) / elapsed * 10.0).round() / 10.0,
        )
    };

    let gpu_live = poll_nvidia_smi_cached(&state);

    Ok(LiveTelemetry {
        cpu_usage_percent,
        ram_used_gb,
        ram_total_gb,
        ram_usage_percent,
        net_rx_kbps,
        net_tx_kbps,
        gpu_temp_c: gpu_live.map(|v| v.0),
        gpu_usage_percent: gpu_live.map(|v| v.1),
        top_processes: procs,
    })
}

#[tauri::command]
pub async fn generate_support_report(state: State<'_, AppState>) -> Result<String, String> {
    let audit = get_system_audit(false, state).await?;

    let (events_text, net_summary, drivers_summary) = tokio::task::spawn_blocking(|| {
        let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$events = Get-WinEvent -FilterHashtable @{LogName='System','Application'; Level=1,2; StartTime=(Get-Date).AddDays(-3)} -MaxEvents 8
if (-not $events) { return "Sin errores críticos recientes en los últimos 3 días." }
$lines = $events | ForEach-Object {
    $msg = ("$($_.Message)" -replace "\s+", " ").Trim()
    if ($msg.Length -gt 140) { $msg = $msg.Substring(0, 140) + "..." }
    "- [$($_.TimeCreated.ToString('yyyy-MM-dd HH:mm'))] ($($_.ProviderName)) $msg"
}
$lines -join "`n"
"#;
        let ev = run_powershell(script)
            .unwrap_or_else(|_| "No se pudo consultar el Visor de Eventos.".to_string());

        let net_str = match network::get_network_audit() {
            Ok(net) => {
                let adapter_desc = net
                    .primary_adapter
                    .as_ref()
                    .map(|a| {
                        format!(
                            "{} ({}, {} Mbps, DNS: {})",
                            a.name,
                            a.media_type,
                            a.link_speed_mbps,
                            if a.current_dns.is_empty() {
                                "DHCP".to_string()
                            } else {
                                a.current_dns.join(", ")
                            }
                        )
                    })
                    .unwrap_or_else(|| "Sin adaptador activo".to_string());
                let gw = net.default_gateway_ip.unwrap_or_else(|| "N/D".to_string());
                format!(
                    "- Adaptador: {}\n- Gateway: {} | 100Mbps Trap: {} | WiFi 2.4G Trap: {} | VPNs: {}",
                    adapter_desc,
                    gw,
                    if net.ethernet_100mbps_trap { "SI" } else { "NO" },
                    if net.wifi_24ghz_trap { "SI" } else { "NO" },
                    if net.active_vpn_names.is_empty() {
                        "Ninguna".to_string()
                    } else {
                        net.active_vpn_names.join(", ")
                    }
                )
            }
            Err(_) => "No se pudo consultar el adaptador de red.".to_string(),
        };

        let drv_str = match drivers::scan_installed_key_drivers() {
            Ok(drv) => {
                let key_lines = drv
                    .drivers
                    .iter()
                    .filter(|d| {
                        d.category == "GPU"
                            || d.category == "Red (Ethernet/Wi-Fi)"
                            || d.status == DriverStatus::Outdated
                    })
                    .take(6)
                    .map(|d| {
                        format!(
                            "- [{}] {} · v{} ({})",
                            d.category, d.device_name, d.version, d.driver_date
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                format!(
                    "Total analizados: {} | Desactualizados: {} | Envejecidos: {}\n{}",
                    drv.total_scanned, drv.outdated_count, drv.aging_count, key_lines
                )
            }
            Err(_) => "No se pudo consultar inventario de drivers.".to_string(),
        };

        (ev, net_str, drv_str)
    })
    .await
    .unwrap_or_else(|_| {
        (
            "No se pudo consultar el Visor de Eventos.".to_string(),
            "N/D".to_string(),
            "N/D".to_string(),
        )
    });

    let p = &audit.profile;
    let gpus_str = if p.gpus.is_empty() {
        "N/D".to_string()
    } else {
        p.gpus
            .iter()
            .map(|g| format!("{} ({:.0} GB VRAM, drv {})", g.name, g.vram_gb, g.driver_version))
            .collect::<Vec<_>>()
            .join(" | ")
    };

    let disks_str = p
        .disks
        .iter()
        .map(|d| {
            format!(
                "- {} [{}]: {:.1}/{:.0} GB libres ({:.1}%) | Salud: {} | Temp: {}",
                d.model,
                d.mount_points.join(", "),
                d.free_gb,
                d.total_gb,
                d.free_percent,
                d.health_status,
                d.temperature_c
                    .map(|t| format!("{}°C", t))
                    .unwrap_or_else(|| "N/D".to_string())
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    let monitors_str = p
        .monitors
        .iter()
        .map(|m| {
            format!(
                "{} ({}x{} @ {}Hz / max {}Hz)",
                m.friendly_name, m.width, m.height, m.current_hz, m.max_supported_hz
            )
        })
        .collect::<Vec<_>>()
        .join(" | ");

    let findings_str = audit
        .findings
        .iter()
        .map(|f| format!("- [{:?}] {}: {}", f.severity, f.title, f.summary))
        .collect::<Vec<_>>()
        .join("\n");

    let minidumps_str = if p.os.minidumps.is_empty() {
        "Ninguno en C:\\Windows\\Minidump".to_string()
    } else {
        p.os
            .minidumps
            .iter()
            .map(|d| format!("- {} ({}, {} KB)", d.file_name, d.modified_at, d.size_kb))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let report = format!(
        "```markdown\n# TunigPulse — Reporte de Diagnóstico (Score: {}/100)\nFecha: {} | OS: {} (Build {}) | Uptime: {:.1}h\n\n## Hardware\n- CPU: {} ({}C/{}T)\n- GPU: {}\n- RAM: {:.0} GB {} @ {} MT/s ({})\n- Monitores: {}\n- Energía: {} | GameMode: {} | GameDVR: {}\n\n## Red y Adaptador\n{}\n\n## Drivers Clave\n{}\n\n## Discos\n{}\n\n## Hallazgos de Auditoría\n{}\n\n## Últimos Minidumps (BSOD)\n{}\n\n## Eventos Críticos / Errores (Últimos 3 días)\n{}\n```",
        audit.health_score,
        p.scanned_at,
        p.os.os_version,
        p.os.build_number,
        p.os.uptime_hours,
        p.cpu.name,
        p.cpu.physical_cores,
        p.cpu.logical_cores,
        gpus_str,
        p.ram.total_gb,
        p.ram.memory_type,
        p.ram.configured_speed_mhz,
        p.ram.channel_mode,
        monitors_str,
        p.power_and_gaming.active_plan_name,
        if p.power_and_gaming.game_mode_enabled { "ON" } else { "OFF" },
        if p.power_and_gaming.game_dvr_background_recording { "ON" } else { "OFF" },
        net_summary,
        drivers_summary,
        disks_str,
        findings_str,
        minidumps_str,
        events_text
    );

    Ok(report)
}

#[tauri::command]
pub fn open_display_settings() -> Result<(), String> {
    Command::new("cmd.exe")
        .args(["/c", "start", "", "ms-settings:display-advanced"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("No se pudo abrir Configuración de Pantalla: {}", e))?;
    Ok(())
}

#[tauri::command]
pub fn open_power_settings() -> Result<(), String> {
    Command::new("control.exe")
        .args(["powercfg.cpl"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("No se pudo abrir Opciones de Energía: {}", e))?;
    Ok(())
}

#[tauri::command]
pub async fn scan_cleaner() -> Result<CleanScanSummary, String> {
    tokio::task::spawn_blocking(cleaner::scan_cleaner_targets)
        .await
        .map_err(|e| format!("Task join error: {}", e))
}

#[tauri::command]
pub async fn run_cleanup(target_ids: Vec<String>) -> Result<CleanExecutionResult, String> {
    tokio::task::spawn_blocking(move || cleaner::execute_cleanup(target_ids))
        .await
        .map_err(|e| format!("Task join error: {}", e))
}

#[tauri::command]
pub async fn run_dism_cleanup() -> Result<DismCleanupResult, String> {
    tokio::task::spawn_blocking(cleaner::run_dism_component_cleanup)
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn scan_space_radar(
    root_path: String,
    min_size_mb: u64,
) -> Result<SpaceRadarResult, String> {
    tokio::task::spawn_blocking(move || cleaner::scan_space_radar(root_path, min_size_mb))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    cleaner::reveal_in_explorer(&path)
}

#[tauri::command]
pub async fn move_to_recycle_bin(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || cleaner::move_file_to_recycle_bin(&path))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub fn get_quick_radar_paths() -> Result<Vec<(String, String)>, String> {
    Ok(cleaner::get_quick_radar_paths())
}

#[tauri::command]
pub async fn get_tweaks(state: State<'_, AppState>) -> Result<Vec<TweakItem>, String> {
    let audit = get_system_audit(false, state).await?;
    let profile = audit.profile;
    tokio::task::spawn_blocking(move || tweaks::get_tweaks_list(&profile))
        .await
        .map_err(|e| format!("Task join error: {}", e))
}

#[tauri::command]
pub async fn apply_tweak(
    tweak_id: String,
    enable: bool,
    state: State<'_, AppState>,
) -> Result<TweakActionResult, String> {
    let audit = get_system_audit(false, state.clone()).await?;
    let profile = audit.profile;
    let res = tokio::task::spawn_blocking(move || tweaks::set_tweak_state(&profile, &tweak_id, enable))
        .await
        .map_err(|e| format!("Task join error: {}", e))??;

    if let Ok(mut guard) = state.cached_audit.lock() {
        *guard = None;
    }
    Ok(res)
}

#[tauri::command]
pub async fn get_gaming_state(state: State<'_, AppState>) -> Result<GamingBoostState, String> {
    let notice = state
        .recovered_boost_notice
        .lock()
        .ok()
        .and_then(|g| g.clone());
    tokio::task::spawn_blocking(move || gaming::get_gaming_boost_state(notice))
        .await
        .map_err(|e| format!("Task join error: {}", e))
}

#[tauri::command]
pub async fn activate_gaming_boost(
    app_exes: Vec<String>,
    pause_search_indexer: bool,
    state: State<'_, AppState>,
) -> Result<GamingBoostState, String> {
    if let Ok(mut guard) = state.recovered_boost_notice.lock() {
        *guard = None;
    }
    tokio::task::spawn_blocking(move || {
        gaming::activate_gaming_boost(app_exes, pause_search_indexer)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn deactivate_gaming_boost(
    relaunch_apps: bool,
    state: State<'_, AppState>,
) -> Result<GamingBoostState, String> {
    if let Ok(mut guard) = state.recovered_boost_notice.lock() {
        *guard = None;
    }
    tokio::task::spawn_blocking(move || gaming::deactivate_gaming_boost(relaunch_apps))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn list_startup_items() -> Result<Vec<StartupItem>, String> {
    tokio::task::spawn_blocking(gaming::list_startup_items)
        .await
        .map_err(|e| format!("Task join error: {}", e))
}

#[tauri::command]
pub async fn toggle_startup_item(
    scope: String,
    name: String,
    enable: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || gaming::toggle_startup_item(&scope, &name, enable))
        .await
        .map_err(|e| format!("Task join error: {}", e))??;
    if let Ok(mut guard) = state.cached_audit.lock() {
        *guard = None;
    }
    Ok(())
}

#[tauri::command]
pub async fn get_security_center_state(
    state: State<'_, AppState>,
) -> Result<SecurityCenterState, String> {
    let notice = state
        .recovered_boost_notice
        .lock()
        .ok()
        .and_then(|g| g.clone());
    tokio::task::spawn_blocking(move || security::get_security_center_state(notice))
        .await
        .map_err(|e| format!("Task join error: {}", e))
}

#[tauri::command]
pub async fn revert_rollback_entry(
    tweak_id: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let msg = tokio::task::spawn_blocking(move || security::revert_rollback_entry(&tweak_id))
        .await
        .map_err(|e| format!("Task join error: {}", e))??;
    if let Ok(mut guard) = state.cached_audit.lock() {
        *guard = None;
    }
    Ok(msg)
}

#[tauri::command]
pub async fn revert_all_rollbacks(state: State<'_, AppState>) -> Result<usize, String> {
    let count = tokio::task::spawn_blocking(security::revert_all_rollbacks)
        .await
        .map_err(|e| format!("Task join error: {}", e))??;
    if let Ok(mut guard) = state.cached_audit.lock() {
        *guard = None;
    }
    Ok(count)
}

#[tauri::command]
pub async fn create_restore_point(description: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || security::create_restore_point(&description))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn get_network_audit() -> Result<NetworkAuditState, String> {
    tokio::task::spawn_blocking(network::get_network_audit)
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn run_ping_jitter_test(custom_host: Option<String>) -> Result<PingTestReport, String> {
    tokio::task::spawn_blocking(move || network::run_ping_jitter_test(custom_host))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn ping_single_sample(host: String) -> Result<LivePingSample, String> {
    tokio::task::spawn_blocking(move || network::ping_single_sample(host))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn set_ethernet_eee_tweak(
    interface_alias: String,
    registry_keyword: String,
    disable_eee: bool,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let chassis = match get_system_audit(false, state).await {
        Ok(audit) => audit.profile.os.chassis,
        Err(_) => ChassisType::Unknown,
    };
    tokio::task::spawn_blocking(move || {
        network::set_ethernet_eee_tweak(chassis, interface_alias, registry_keyword, disable_eee)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn run_dns_benchmark() -> Result<Vec<DnsBenchmarkResult>, String> {
    tokio::task::spawn_blocking(network::run_dns_benchmark)
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn apply_dns_provider(
    interface_index: u32,
    interface_alias: String,
    provider_name: String,
    servers: Vec<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        network::apply_dns_provider(interface_index, interface_alias, provider_name, servers)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn set_network_throttling_tweak(disable_throttling: bool) -> Result<String, String> {
    tokio::task::spawn_blocking(move || network::set_network_throttling_tweak(disable_throttling))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn flush_dns_cache() -> Result<String, String> {
    tokio::task::spawn_blocking(network::flush_dns_cache)
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn scan_debloat(state: State<'_, AppState>) -> Result<DebloatScanState, String> {
    let chassis = match get_system_audit(false, state).await {
        Ok(audit) => audit.profile.os.chassis,
        Err(_) => ChassisType::Unknown,
    };
    tokio::task::spawn_blocking(move || debloat::scan_debloat_state(chassis))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn remove_bloat_packages(ids: Vec<String>) -> Result<DebloatActionResult, String> {
    tokio::task::spawn_blocking(move || debloat::remove_bloat_packages(ids))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn set_anti_reinstall_policy(enable: bool) -> Result<String, String> {
    tokio::task::spawn_blocking(move || debloat::set_anti_reinstall_policy(enable))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn list_winget_upgrades() -> Result<Vec<WingetUpgradeItem>, String> {
    tokio::task::spawn_blocking(debloat::list_winget_upgrades)
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn run_winget_upgrade(app_ids: Vec<String>) -> Result<WingetUpgradeResult, String> {
    tokio::task::spawn_blocking(move || debloat::run_winget_upgrade(app_ids))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub fn get_admin_status(state: State<'_, AppState>) -> bool {
    state.is_admin
}

#[tauri::command]
pub fn relaunch_as_admin(app: tauri::AppHandle) -> Result<(), String> {
    maintenance::relaunch_as_admin(&app)
}

#[tauri::command]
pub async fn scan_crash_doctor() -> Result<CrashDoctorReport, String> {
    tokio::task::spawn_blocking(maintenance::scan_crash_doctor)
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn run_windows_repair(action: String) -> Result<RepairCommandResult, String> {
    tokio::task::spawn_blocking(move || maintenance::run_windows_repair(&action))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub fn reset_baseline(state: State<'_, AppState>) -> Result<(), String> {
    security::reset_baseline()?;
    if let Ok(mut guard) = state.cached_audit.lock() {
        *guard = None;
    }
    Ok(())
}

#[tauri::command]
pub fn hide_to_tray(window: tauri::Window) -> Result<(), String> {
    window
        .hide()
        .map_err(|e| format!("No se pudo ocultar la ventana a la bandeja: {}", e))
}

#[tauri::command]
pub async fn get_thermal_snapshot(
    force_wmi: bool,
    state: State<'_, AppState>,
) -> Result<ThermalSnapshot, String> {
    let need_wmi = force_wmi
        || state
            .last_wmi_thermal_poll
            .lock()
            .map(|g| g.0.elapsed() >= Duration::from_secs(6) || g.1.is_none())
            .unwrap_or(true);

    let snap = tokio::task::spawn_blocking(move || thermals::read_thermal_snapshot(need_wmi))
        .await
        .map_err(|e| format!("Task join error: {}", e))?;

    if need_wmi {
        if let Ok(mut guard) = state.last_wmi_thermal_poll.lock() {
            *guard = (Instant::now(), Some(snap.clone()));
        }
        return Ok(snap);
    }

    // Merge fresh GPU/system sensors with cached WMI/SMART sensors so SSD/ACPI temps stay visible on fast ticks
    let mut merged = snap.clone();
    if let Ok(guard) = state.last_wmi_thermal_poll.lock() {
        if let Some(cached) = &guard.1 {
            let mut existing_ids: std::collections::HashSet<String> =
                merged.sensors.iter().map(|s| s.id.clone()).collect();
            for s in &cached.sensors {
                if s.source != "NVIDIA NVML" && existing_ids.insert(s.id.clone()) {
                    merged.sensors.push(s.clone());
                }
            }
            merged.has_direct_cpu_sensor =
                merged.has_direct_cpu_sensor || cached.has_direct_cpu_sensor;
            merged.lhm_detected = merged.lhm_detected || cached.lhm_detected;
        }
    }
    Ok(merged)
}

#[tauri::command]
pub async fn check_app_update() -> Result<AppUpdateInfo, String> {
    tokio::task::spawn_blocking(updater::check_app_update)
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn download_and_launch_update(download_url: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || updater::download_and_launch_update(&download_url))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    updater::open_external_url(&url)
}

#[tauri::command]
pub async fn scan_installed_drivers() -> Result<DriverAuditSummary, String> {
    tokio::task::spawn_blocking(drivers::scan_installed_key_drivers)
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn check_windows_update_drivers() -> Result<Vec<WindowsUpdateDriverItem>, String> {
    tokio::task::spawn_blocking(drivers::check_windows_update_drivers)
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub fn open_windows_optional_updates() -> Result<(), String> {
    drivers::open_windows_optional_updates()
}

#[tauri::command]
pub async fn backup_third_party_drivers() -> Result<DriverBackupResult, String> {
    tokio::task::spawn_blocking(drivers::backup_third_party_drivers)
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn list_essential_apps() -> Result<Vec<EssentialAppItem>, String> {
    tokio::task::spawn_blocking(debloat::list_essential_apps)
        .await
        .map_err(|e| format!("Task join error: {}", e))
}

#[tauri::command]
pub async fn install_essential_apps(
    winget_ids: Vec<String>,
) -> Result<EssentialInstallResult, String> {
    tokio::task::spawn_blocking(move || debloat::install_essential_apps(winget_ids))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

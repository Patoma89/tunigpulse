use crate::powershell::run_powershell;
use crate::security::app_data_dir;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use sysinfo::{Pid, ProcessesToUpdate, System};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_BINARY};
use winreg::{RegKey, RegValue};

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamingCandidateApp {
    pub exe_name: String,
    pub display_name: String,
    pub category: String,
    pub ram_mb: f64,
    pub process_count: usize,
    pub exe_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClosedAppRecord {
    pub exe_name: String,
    pub display_name: String,
    pub exe_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveBoostSession {
    pub started_at: String,
    pub paused_wsearch: bool,
    pub closed_apps: Vec<ClosedAppRecord>,
    pub estimated_freed_mb: f64,
    #[serde(default)]
    pub auto_triggered_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamingBoostState {
    pub is_active: bool,
    pub active_session: Option<ActiveBoostSession>,
    pub running_candidates: Vec<GamingCandidateApp>,
    pub wsearch_running: bool,
    pub available_ram_gb: f64,
    pub recovered_boost_notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub scope: String,
    pub scope_label: String,
    pub enabled: bool,
    pub is_protected: bool,
    pub protection_note: Option<String>,
}

struct CandidateSpec {
    exe_lower: &'static str,
    display_name: &'static str,
    category: &'static str,
}

const CLOSABLE_BACKGROUND_APPS: &[CandidateSpec] = &[
    CandidateSpec { exe_lower: "epicgameslauncher.exe", display_name: "Epic Games Launcher", category: "Launcher" },
    CandidateSpec { exe_lower: "eadesktop.exe", display_name: "EA App", category: "Launcher" },
    CandidateSpec { exe_lower: "upc.exe", display_name: "Ubisoft Connect", category: "Launcher" },
    CandidateSpec { exe_lower: "battle.net.exe", display_name: "Battle.net", category: "Launcher" },
    CandidateSpec { exe_lower: "riotclientservices.exe", display_name: "Riot Client", category: "Launcher" },
    CandidateSpec { exe_lower: "creative cloud.exe", display_name: "Adobe Creative Cloud", category: "Updater" },
    CandidateSpec { exe_lower: "ccxprocess.exe", display_name: "Adobe CCX Process", category: "Updater" },
    CandidateSpec { exe_lower: "adobecollabsync.exe", display_name: "Adobe Collab Sync", category: "Updater" },
    CandidateSpec { exe_lower: "adobeipcbroker.exe", display_name: "Adobe IPC Broker", category: "Updater" },
    CandidateSpec { exe_lower: "widgets.exe", display_name: "Windows Widgets", category: "Windows" },
    CandidateSpec { exe_lower: "phoneexperiencehost.exe", display_name: "Enlace Móvil", category: "Windows" },
    CandidateSpec { exe_lower: "ms-teams.exe", display_name: "Microsoft Teams", category: "Comunicación" },
    CandidateSpec { exe_lower: "teams.exe", display_name: "Microsoft Teams", category: "Comunicación" },
    CandidateSpec { exe_lower: "onedrive.exe", display_name: "Microsoft OneDrive", category: "Sync" },
    CandidateSpec { exe_lower: "spotify.exe", display_name: "Spotify", category: "Media" },
    CandidateSpec { exe_lower: "msedge.exe", display_name: "Microsoft Edge", category: "Navegador" },
    CandidateSpec { exe_lower: "chrome.exe", display_name: "Google Chrome", category: "Navegador" },
];

pub fn is_protected_process(exe_name: &str) -> bool {
    let lower = exe_name.trim().to_lowercase();
    let exact_protected = [
        "system",
        "system idle process",
        "registry",
        "memory compression",
        "ntoskrnl.exe",
        "smss.exe",
        "wininit.exe",
        "services.exe",
        "explorer.exe",
        "dwm.exe",
        "csrss.exe",
        "lsass.exe",
        "svchost.exe",
        "winlogon.exe",
        "audiodg.exe",
        "ctfmon.exe",
        "taskmgr.exe",
        "fontdrvhost.exe",
        "sihost.exe",
        "taskhostw.exe",
        "runtimebroker.exe",
        "shellexperiencehost.exe",
        "startmenuexperiencehost.exe",
        "searchhost.exe",
        "conhost.exe",
        "spoolsv.exe",
        "dllhost.exe",
        "applicationframehost.exe",
        "textinputhost.exe",
        "tunigpulse.exe",
        "msedgewebview2.exe",
        "discord.exe",
        "discordptb.exe",
        "discordcanary.exe",
        "obs64.exe",
        "obs32.exe",
        "meldstudio.exe",
        "meld.exe",
        "trcc.exe",
        "trcccontrol.exe",
        "msiafterburner.exe",
        "rtss.exe",
        "ghelper.exe",
        "vgc.exe",
        "vgtray.exe",
        "faceitclient.exe",
        "beservice.exe",
        "msmpeng.exe",
    ];
    if exact_protected.contains(&lower.as_str()) {
        return true;
    }

    let protected_prefixes = [
        "lghub",
        "razer",
        "icue",
        "corsair",
        "steelseries",
        "logioptionsplus",
        "easyanticheat",
        "voicemeeter",
        "securityhealth",
        "thermalright",
        "meldstudio",
    ];
    protected_prefixes.iter().any(|p| lower.starts_with(p))
}

fn boost_session_path() -> PathBuf {
    app_data_dir().join("active_boost_session.json")
}

pub fn load_active_session() -> Option<ActiveBoostSession> {
    let raw = fs::read_to_string(boost_session_path()).ok()?;
    serde_json::from_str::<ActiveBoostSession>(&raw).ok()
}

fn save_active_session(session: &ActiveBoostSession) -> Result<(), String> {
    let json = serde_json::to_string_pretty(session)
        .map_err(|e| format!("Error serializando sesión de boost: {}", e))?;
    fs::write(boost_session_path(), json)
        .map_err(|e| format!("Error guardando sesión de boost: {}", e))
}

fn is_wsearch_running() -> bool {
    run_powershell("(Get-Service -Name 'WSearch' -ErrorAction SilentlyContinue).Status -eq 'Running'")
        .map(|s| s.eq_ignore_ascii_case("True"))
        .unwrap_or(false)
}

pub fn recover_dirty_boost_session_on_startup() -> Option<String> {
    let path = boost_session_path();
    if !path.exists() {
        return None;
    }
    let session = load_active_session();
    if let Some(sess) = &session {
        if sess.paused_wsearch {
            let _ = run_powershell("Start-Service -Name 'WSearch' -ErrorAction SilentlyContinue");
        }
    } else {
        let _ = run_powershell("Start-Service -Name 'WSearch' -ErrorAction SilentlyContinue");
    }
    let _ = fs::remove_file(&path);
    Some(
        "Watchdog: Se detectó una sesión previa de Modo Juego interrumpida (cierre inesperado o corte de luz) y se restauraron automáticamente los servicios pausados.".to_string(),
    )
}

pub fn get_gaming_boost_state(recovered_boost_notice: Option<String>) -> GamingBoostState {
    let mut sys = System::new_all();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.refresh_memory();

    let mut grouped: HashMap<&'static str, GamingCandidateApp> = HashMap::new();

    for proc_info in sys.processes().values() {
        let name = proc_info.name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        if is_protected_process(&lower) {
            continue;
        }
        if let Some(spec) = CLOSABLE_BACKGROUND_APPS
            .iter()
            .find(|c| c.exe_lower == lower)
        {
            let ram_mb = proc_info.memory() as f64 / (1024.0 * 1024.0);
            let exe_path = proc_info
                .exe()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();

            let entry = grouped
                .entry(spec.exe_lower)
                .or_insert_with(|| GamingCandidateApp {
                    exe_name: name.clone(),
                    display_name: spec.display_name.to_string(),
                    category: spec.category.to_string(),
                    ram_mb: 0.0,
                    process_count: 0,
                    exe_path: exe_path.clone(),
                });
            entry.ram_mb = ((entry.ram_mb + ram_mb) * 10.0).round() / 10.0;
            entry.process_count += 1;
            if entry.exe_path.is_empty() && !exe_path.is_empty() {
                entry.exe_path = exe_path;
            }
        }
    }

    let mut running_candidates: Vec<GamingCandidateApp> = grouped.into_values().collect();
    running_candidates.sort_by(|a, b| {
        b.ram_mb
            .partial_cmp(&a.ram_mb)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let active_session = load_active_session();
    let available_ram_gb =
        (sys.available_memory() as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;

    GamingBoostState {
        is_active: active_session.is_some(),
        active_session,
        running_candidates,
        wsearch_running: is_wsearch_running(),
        available_ram_gb,
        recovered_boost_notice,
    }
}

pub fn activate_gaming_boost(
    app_exes: Vec<String>,
    pause_search_indexer: bool,
) -> Result<GamingBoostState, String> {
    activate_gaming_boost_with_trigger(app_exes, pause_search_indexer, None)
}

pub fn activate_gaming_boost_with_trigger(
    app_exes: Vec<String>,
    pause_search_indexer: bool,
    auto_triggered_by: Option<String>,
) -> Result<GamingBoostState, String> {
    let current = get_gaming_boost_state(None);
    let mut closed_apps: Vec<ClosedAppRecord> = Vec::new();
    let mut estimated_freed_mb = 0.0;

    let allowed_exes: Vec<String> = app_exes
        .into_iter()
        .filter(|exe| {
            let lower = exe.to_lowercase();
            !is_protected_process(&lower)
                && CLOSABLE_BACKGROUND_APPS
                    .iter()
                    .any(|spec| spec.exe_lower == lower)
        })
        .collect();

    for exe in &allowed_exes {
        if let Some(cand) = current
            .running_candidates
            .iter()
            .find(|c| c.exe_name.eq_ignore_ascii_case(exe))
        {
            let proc_base = cand
                .exe_name
                .strip_suffix(".exe")
                .or_else(|| cand.exe_name.strip_suffix(".EXE"))
                .unwrap_or(&cand.exe_name);
            let escaped = proc_base.replace('\'', "''");
            let _ = run_powershell(&format!(
                "Stop-Process -Name '{}' -Force -ErrorAction SilentlyContinue",
                escaped
            ));
            estimated_freed_mb += cand.ram_mb;
            closed_apps.push(ClosedAppRecord {
                exe_name: cand.exe_name.clone(),
                display_name: cand.display_name.clone(),
                exe_path: cand.exe_path.clone(),
            });
        }
    }

    let mut paused_wsearch = false;
    if pause_search_indexer
        && current.wsearch_running
        && run_powershell("Stop-Service -Name 'WSearch' -Force -ErrorAction SilentlyContinue").is_ok()
    {
        paused_wsearch = true;
    }

    let session = ActiveBoostSession {
        started_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        paused_wsearch,
        closed_apps,
        estimated_freed_mb: (estimated_freed_mb * 10.0).round() / 10.0,
        auto_triggered_by,
    };
    save_active_session(&session)?;

    Ok(get_gaming_boost_state(None))
}

pub fn detect_running_watched_game(watched_exes: &[String]) -> Option<String> {
    if watched_exes.is_empty() {
        return None;
    }
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    for proc_info in sys.processes().values() {
        let pname = proc_info.name().to_string_lossy();
        for target in watched_exes {
            let t = target.trim();
            if !t.is_empty() && pname.eq_ignore_ascii_case(t) {
                return Some(pname.to_string());
            }
        }
    }
    None
}

pub fn terminate_user_process(pid: u32, expected_name: &str) -> Result<String, String> {
    if pid <= 4 {
        return Err("Proceso crítico del kernel protegido: no se puede cerrar.".to_string());
    }
    if pid == std::process::id() {
        return Err("No podés cerrar TunigPulse desde el radar de procesos.".to_string());
    }

    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let target_pid = Pid::from_u32(pid);
    let proc_info = sys
        .process(target_pid)
        .ok_or_else(|| format!("El proceso {} (PID {}) ya no está en ejecución.", expected_name, pid))?;

    let actual_name = proc_info.name().to_string_lossy().to_string();
    if !actual_name.eq_ignore_ascii_case(expected_name.trim()) {
        return Err(format!(
            "El PID {} ahora corresponde a '{}' y no a '{}'. Refrescando por seguridad.",
            pid, actual_name, expected_name
        ));
    }
    if is_protected_process(&actual_name) {
        return Err(format!(
            "'{}' está protegido por seguridad de Windows/Anti-Cheat.",
            actual_name
        ));
    }

    if proc_info.kill() {
        Ok(format!("Proceso '{}' (PID {}) cerrado.", actual_name, pid))
    } else {
        Err(format!(
            "Windows rechazó el cierre de '{}' (puede requerir Administrador).",
            actual_name
        ))
    }
}

pub fn restart_windows_audio_services() -> Result<String, String> {
    if !crate::maintenance::is_running_as_admin() {
        return Err(
            "Audio Quick-Fix requiere permisos de Administrador para reiniciar el servicio de Audio de Windows."
                .to_string(),
        );
    }

    run_powershell(
        r#"
$ErrorActionPreference = 'Stop'
Restart-Service -Name 'Audiosrv' -Force -ErrorAction Stop
Restart-Service -Name 'AudioEndpointBuilder' -Force -ErrorAction SilentlyContinue
Start-Service -Name 'Audiosrv' -ErrorAction SilentlyContinue
Write-Output 'OK'
"#,
    )?;

    Ok("Servicios de Audio (Audiosrv & AudioEndpointBuilder) reiniciados correctamente.".to_string())
}

pub fn deactivate_gaming_boost(relaunch_apps: bool) -> Result<GamingBoostState, String> {
    let session = load_active_session();
    if let Some(sess) = session {
        if sess.paused_wsearch {
            let _ = run_powershell("Start-Service -Name 'WSearch' -ErrorAction SilentlyContinue");
        }
        if relaunch_apps {
            for app in sess.closed_apps {
                if !app.exe_path.is_empty() && Path::new(&app.exe_path).exists() {
                    let _ = Command::new(&app.exe_path)
                        .creation_flags(CREATE_NO_WINDOW)
                        .spawn();
                }
            }
        }
    }
    let _ = fs::remove_file(boost_session_path());
    Ok(get_gaming_boost_state(None))
}

pub fn decode_startup_approved(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return true;
    }
    // Windows StartupApproved: 0x02 / 0x06 => enabled, 0x03 / 0x01 => disabled
    bytes[0].is_multiple_of(2)
}

pub fn encode_startup_approved(enable: bool) -> Vec<u8> {
    let flag: u8 = if enable { 0x02 } else { 0x03 };
    vec![flag, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
}

fn read_startup_approved(
    root: winreg::HKEY,
    approved_subkey: &str,
    name: &str,
) -> bool {
    let Ok(key) = RegKey::predef(root).open_subkey(approved_subkey) else {
        return true;
    };
    let Ok(val) = key.get_raw_value(name) else {
        return true;
    };
    decode_startup_approved(&val.bytes)
}

fn is_protected_startup_name(name: &str, command: &str) -> Option<String> {
    let combined = format!("{} {}", name, command).to_lowercase();
    if combined.contains("securityhealth") || combined.contains("windowsdefender") {
        return Some("Seguridad de Windows: no recomendado desactivar.".to_string());
    }
    if combined.contains("vgtray") || combined.contains("vanguard") {
        return Some("Anti-Cheat Vanguard: si lo desactivás, Valorant requerirá reiniciar para jugar.".to_string());
    }
    if combined.contains("rtkaudu") || combined.contains("realtek") {
        return Some("Servicio de audio Realtek: controla detección de jack/micrófono.".to_string());
    }
    None
}

pub fn list_startup_items() -> Vec<StartupItem> {
    let mut items = Vec::new();

    let reg_sources = [
        (
            "hkcu_run",
            "Usuario (HKCU Run)",
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        (
            "hklm_run",
            "Sistema (HKLM Run)",
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        (
            "hklm_run32",
            "Sistema 32-bit (WOW6432)",
            HKEY_LOCAL_MACHINE,
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
        ),
    ];

    for (scope, scope_label, run_root, run_subkey, app_root, app_subkey) in reg_sources {
        if let Ok(key) = RegKey::predef(run_root).open_subkey(run_subkey) {
            for (name, val) in key.enum_values().filter_map(Result::ok) {
                let command = val.to_string();
                let enabled = read_startup_approved(app_root, app_subkey, &name);
                let protection_note = is_protected_startup_name(&name, &command);
                items.push(StartupItem {
                    id: format!("{}:{}", scope, name),
                    name,
                    command,
                    scope: scope.to_string(),
                    scope_label: scope_label.to_string(),
                    enabled,
                    is_protected: protection_note.is_some(),
                    protection_note,
                });
            }
        }
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        let folder = Path::new(&appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        if let Ok(entries) = fs::read_dir(&folder) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let enabled = read_startup_approved(
                    HKEY_CURRENT_USER,
                    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
                    &name,
                );
                let cmd = entry.path().to_string_lossy().to_string();
                let protection_note = is_protected_startup_name(&name, &cmd);
                items.push(StartupItem {
                    id: format!("startup_folder:{}", name),
                    name,
                    command: cmd,
                    scope: "startup_folder".to_string(),
                    scope_label: "Carpeta Inicio".to_string(),
                    enabled,
                    is_protected: protection_note.is_some(),
                    protection_note,
                });
            }
        }
    }

    items.sort_by(|a, b| b.enabled.cmp(&a.enabled).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    items
}

pub fn toggle_startup_item(scope: &str, name: &str, enable: bool) -> Result<(), String> {
    let (root, subkey) = match scope {
        "hkcu_run" => (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        "hklm_run" => (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        "hklm_run32" => (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
        ),
        "startup_folder" => (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
        ),
        _ => return Err(format!("Scope de inicio desconocido: {}", scope)),
    };

    let (key, _) = RegKey::predef(root)
        .create_subkey(subkey)
        .map_err(|e| format!("Error abriendo StartupApproved ({}): {}", subkey, e))?;

    let reg_val = RegValue {
        vtype: REG_BINARY,
        bytes: encode_startup_approved(enable),
    };
    key.set_raw_value(name, &reg_val)
        .map_err(|e| format!("No se pudo cambiar estado de '{}': {}", name, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_whitelist_never_allows_discord_webview2_or_anticheats() {
        assert!(is_protected_process("Discord.exe"));
        assert!(is_protected_process("msedgewebview2.exe"));
        assert!(is_protected_process("tunigpulse.exe"));
        assert!(is_protected_process("obs64.exe"));
        assert!(is_protected_process("lghub_agent.exe"));
        assert!(is_protected_process("RazerCentralService.exe"));
        assert!(is_protected_process("vgc.exe"));
        assert!(is_protected_process("EasyAntiCheat_EOS.exe"));
        assert!(is_protected_process("explorer.exe"));
        assert!(is_protected_process("dwm.exe"));
        assert!(is_protected_process("RuntimeBroker.exe"));
        assert!(is_protected_process("StartMenuExperienceHost.exe"));
        assert!(!is_protected_process("EpicGamesLauncher.exe"));
        assert!(!is_protected_process("CCXProcess.exe"));
    }

    #[test]
    fn startup_approved_bytes_encode_decode() {
        let on_bytes = encode_startup_approved(true);
        let off_bytes = encode_startup_approved(false);
        assert_eq!(on_bytes.len(), 12);
        assert_eq!(off_bytes.len(), 12);
        assert!(decode_startup_approved(&on_bytes));
        assert!(!decode_startup_approved(&off_bytes));
    }
}

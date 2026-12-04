use crate::models::{ChassisType, CpuArchClass, SystemProfile};
use crate::powershell::run_powershell;
use crate::security::{
    has_rollback_entry, record_rollback_if_absent, revert_rollback_entry, RegistryBackupItem,
    RollbackActionKind, RollbackEntry,
};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WRITE};
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const BALANCED_GUID: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const USB_SUBGROUP: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
const USB_SELECTIVE_SUSPEND: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";
const PCIE_SUBGROUP: &str = "501a4d13-42af-4429-9fd1-a8218c268e20";
const PCIE_ASPM: &str = "ee12f906-d277-404b-b6da-e5fa1a576df5";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TweakApplicability {
    Recommended,
    Optional,
    NotRecommended,
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakItem {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub hardware_reason: String,
    pub impact_label: String,
    pub applicability: TweakApplicability,
    pub is_applied: bool,
    pub has_rollback: bool,
    pub requires_reboot: bool,
    pub blocked_reason: Option<String>,
    pub extra_metric: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TweakActionResult {
    pub tweak_id: String,
    pub applied: bool,
    pub message: String,
}

pub fn parse_powercfg_ac_hex(output: &str) -> Option<u32> {
    let mut hex_values: Vec<u32> = Vec::new();
    for line in output.lines() {
        for token in line.split_whitespace() {
            let clean = token.trim_matches(|c: char| !c.is_ascii_alphanumeric());
            if let Some(hex) = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X")) {
                if !hex.is_empty() && hex.len() <= 8 {
                    if let Ok(val) = u32::from_str_radix(hex, 16) {
                        hex_values.push(val);
                    }
                }
            }
        }
    }
    if hex_values.len() >= 2 {
        Some(hex_values[hex_values.len() - 2])
    } else {
        hex_values.last().copied()
    }
}

pub(crate) fn query_powercfg_ac_value(scheme_guid: &str, subgroup: &str, setting: &str) -> Option<u32> {
    let out = Command::new("powercfg")
        .args(["/q", scheme_guid, subgroup, setting])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_powercfg_ac_hex(&text)
}

fn read_reg_dword(hive: winreg::HKEY, subkey: &str, value_name: &str) -> Option<u32> {
    RegKey::predef(hive)
        .open_subkey(subkey)
        .ok()?
        .get_value::<u32, _>(value_name)
        .ok()
}

fn read_reg_string(hive: winreg::HKEY, subkey: &str, value_name: &str) -> Option<String> {
    RegKey::predef(hive)
        .open_subkey(subkey)
        .ok()?
        .get_value::<String, _>(value_name)
        .ok()
}

fn write_reg_dword(hive: winreg::HKEY, subkey: &str, value_name: &str, val: u32) -> Result<(), String> {
    let (key, _) = RegKey::predef(hive)
        .create_subkey(subkey)
        .map_err(|e| format!("Error accediendo a {}: {}", subkey, e))?;
    key.set_value(value_name, &val)
        .map_err(|e| format!("Error escribiendo {}: {}", value_name, e))
}

fn write_reg_string(hive: winreg::HKEY, subkey: &str, value_name: &str, val: &str) -> Result<(), String> {
    let (key, _) = RegKey::predef(hive)
        .create_subkey(subkey)
        .map_err(|e| format!("Error accediendo a {}: {}", subkey, e))?;
    key.set_value(value_name, &val)
        .map_err(|e| format!("Error escribiendo {}: {}", value_name, e))
}

fn backup_reg_dword(hive_name: &str, hive: winreg::HKEY, subkey: &str, value_name: &str) -> RegistryBackupItem {
    RegistryBackupItem {
        hive: hive_name.to_string(),
        subkey: subkey.to_string(),
        value_name: value_name.to_string(),
        value_kind: "dword".to_string(),
        previous_dword: read_reg_dword(hive, subkey, value_name),
        previous_string: None,
    }
}

fn backup_reg_string(hive_name: &str, hive: winreg::HKEY, subkey: &str, value_name: &str) -> RegistryBackupItem {
    RegistryBackupItem {
        hive: hive_name.to_string(),
        subkey: subkey.to_string(),
        value_name: value_name.to_string(),
        value_kind: "string".to_string(),
        previous_dword: None,
        previous_string: read_reg_string(hive, subkey, value_name),
    }
}

fn delete_reg_value(hive: winreg::HKEY, subkey: &str, value_name: &str) {
    if let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(subkey, KEY_WRITE) {
        let _ = key.delete_value(value_name);
    }
}

pub fn evaluate_ads_widgets_state(
    sys_sugg: u32,
    taskbar_da: u32,
    dsh_policy_off: bool,
    has_rollback: bool,
) -> (bool, Option<String>) {
    let ads_off = sys_sugg == 0;
    let widgets_off = taskbar_da == 0 || dsh_policy_off;
    if ads_off && widgets_off {
        let label = if dsh_policy_off && taskbar_da != 0 {
            "Anuncios Off · Widgets Off (Política)"
        } else {
            "Anuncios Off · Widgets Off"
        };
        (true, Some(label.to_string()))
    } else if ads_off && has_rollback {
        (true, Some("Anuncios Off · Widgets requiere Admin".to_string()))
    } else if ads_off {
        (false, Some("Anuncios Off · Widgets activo".to_string()))
    } else {
        (false, None)
    }
}

fn hiberfil_size_gb() -> Option<f64> {
    let p = Path::new(r"C:\hiberfil.sys");
    let meta = fs::metadata(p).ok()?;
    Some((meta.len() as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0)
}

pub fn get_tweaks_list(profile: &SystemProfile) -> Vec<TweakItem> {
    let is_laptop = profile.os.chassis == ChassisType::Laptop;
    let scheme = if profile.power_and_gaming.active_plan_guid.is_empty() {
        BALANCED_GUID
    } else {
        profile.power_and_gaming.active_plan_guid.as_str()
    };

    // 1. Power Plan Balanced
    let balanced_app = match profile.cpu.arch_class {
        CpuArchClass::AmdRyzenX3DDualCcd
        | CpuArchClass::AmdRyzenX3D
        | CpuArchClass::AmdRyzenModern
        | CpuArchClass::IntelHybrid => TweakApplicability::Recommended,
        CpuArchClass::Standard => TweakApplicability::Optional,
    };
    let is_balanced = profile.power_and_gaming.plan_kind == "Balanced"
        || profile.power_and_gaming.plan_kind == "AmdRyzenBalanced";

    let plan_reason = match profile.cpu.arch_class {
        CpuArchClass::AmdRyzenX3DDualCcd | CpuArchClass::AmdRyzenX3D => {
            "Ryzen X3D necesita Equilibrado para Core Parking y Precision Boost 2."
        }
        CpuArchClass::AmdRyzenModern => {
            "Ryzen moderno (CPPC2) logra boost más alto y menor temperatura en Equilibrado."
        }
        CpuArchClass::IntelHybrid => {
            "Intel Thread Director (P-Cores + E-Cores) está calibrado sobre el plan Equilibrado."
        }
        CpuArchClass::Standard => "Plan recomendado por defecto en Windows moderno.",
    };

    // 2. USB Selective Suspend Off
    let usb_ac = query_powercfg_ac_value(scheme, USB_SUBGROUP, USB_SELECTIVE_SUSPEND);
    let usb_off = usb_ac == Some(0);

    // 3. PCIe ASPM Off
    let pcie_ac = query_powercfg_ac_value(scheme, PCIE_SUBGROUP, PCIE_ASPM);
    let pcie_off = pcie_ac == Some(0);

    // 4. GameDVR Off (keeping Game Bar)
    let dvr_policy = read_reg_dword(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Policies\Microsoft\Windows\GameDVR",
        "AllowGameDVR",
    );
    let app_cap = read_reg_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        "AppCaptureEnabled",
    );
    let hist_cap = read_reg_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        "HistoricalCaptureEnabled",
    );
    let game_dvr_off = !crate::hardware::is_gamedvr_background_recording_active(
        dvr_policy, app_cap, hist_cap,
    );

    // 5. Game Mode On
    let game_mode_on = read_reg_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\GameBar",
        "AutoGameModeEnabled",
    )
    .map(|v| v == 1)
    .unwrap_or(true);

    // 6. Mouse Acceleration Off
    let mouse_speed = read_reg_string(HKEY_CURRENT_USER, r"Control Panel\Mouse", "MouseSpeed")
        .unwrap_or_else(|| "1".to_string());
    let t1 = read_reg_string(HKEY_CURRENT_USER, r"Control Panel\Mouse", "MouseThreshold1")
        .unwrap_or_else(|| "6".to_string());
    let t2 = read_reg_string(HKEY_CURRENT_USER, r"Control Panel\Mouse", "MouseThreshold2")
        .unwrap_or_else(|| "10".to_string());
    let mouse_accel_off = mouse_speed == "0" && t1 == "0" && t2 == "0";

    // 7. Hibernation Off (Desktop only)
    let hiber_size = hiberfil_size_gb();
    let hibernation_off = hiber_size.is_none()
        && read_reg_dword(
            HKEY_LOCAL_MACHINE,
            r"SYSTEM\CurrentControlSet\Control\Power",
            "HibernateEnabled",
        ) == Some(0);

    // 8. Windows Ads & Widgets Off
    let sys_sugg = read_reg_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        "SystemPaneSuggestionsEnabled",
    )
    .unwrap_or(1);
    let taskbar_da = read_reg_dword(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        "TaskbarDa",
    )
    .unwrap_or(1);
    let dsh_policy_off = read_reg_dword(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Policies\Microsoft\Dsh",
        "AllowNewsAndInterests",
    ) == Some(0);
    let (ads_widgets_off, ads_widgets_metric) = evaluate_ads_widgets_state(
        sys_sugg,
        taskbar_da,
        dsh_policy_off,
        has_rollback_entry("windows_ads_widgets_off"),
    );

    vec![
        TweakItem {
            id: "power_plan_balanced".to_string(),
            name: "Plan de Energía Equilibrado (CPPC2 / Thread Director)".to_string(),
            category: "Energía & CPU".to_string(),
            description: "Fija el plan Equilibrado oficial de Windows sin limitar el boost máximo de tu CPU.".to_string(),
            hardware_reason: plan_reason.to_string(),
            impact_label: "Boost CPU + Temperaturas".to_string(),
            applicability: balanced_app,
            is_applied: is_balanced,
            has_rollback: has_rollback_entry("power_plan_balanced"),
            requires_reboot: false,
            blocked_reason: None,
            extra_metric: Some(format!("Actual: {}", profile.power_and_gaming.active_plan_name)),
        },
        TweakItem {
            id: "usb_selective_suspend_off".to_string(),
            name: "Desactivar Suspensión Selectiva de USB (Solo AC)".to_string(),
            category: "Energía & CPU".to_string(),
            description: "Evita que Windows duerma puertos USB y cause micro-cortes en receptores inalámbricos de mouse o auriculares.".to_string(),
            hardware_reason: if is_laptop {
                "Bloqueado en Notebook: evita drenaje innecesario de batería.".to_string()
            } else {
                "Desktop detectado: mantiene polling USB estable sin afectar los C-States del CPU.".to_string()
            },
            impact_label: "Estabilidad Periféricos".to_string(),
            applicability: if is_laptop {
                TweakApplicability::Blocked
            } else {
                TweakApplicability::Recommended
            },
            is_applied: usb_off,
            has_rollback: has_rollback_entry("usb_selective_suspend_off"),
            requires_reboot: false,
            blocked_reason: if is_laptop {
                Some("Bloqueado en Notebook para proteger la autonomía de batería.".to_string())
            } else {
                None
            },
            extra_metric: None,
        },
        TweakItem {
            id: "pcie_aspm_off".to_string(),
            name: "Desactivar PCIe Link State Power Management (ASPM)".to_string(),
            category: "Energía & CPU".to_string(),
            description: "Desactiva el ahorro de estado del bus PCIe para que la GPU/NVMe no tengan latencia al despertar.".to_string(),
            hardware_reason: if is_laptop {
                "Bloqueado en Notebook: desactivar ASPM eleva consumo en reposo y calor en chasis.".to_string()
            } else {
                "Desktop detectado: mejora respuesta de GPU sin romper el reposo de núcleos del CPU.".to_string()
            },
            impact_label: "Baja Latencia GPU/NVMe".to_string(),
            applicability: if is_laptop {
                TweakApplicability::Blocked
            } else {
                TweakApplicability::Recommended
            },
            is_applied: pcie_off,
            has_rollback: has_rollback_entry("pcie_aspm_off"),
            requires_reboot: false,
            blocked_reason: if is_laptop {
                Some("Bloqueado en Notebook para evitar calentamiento y gasto de batería.".to_string())
            } else {
                None
            },
            extra_metric: None,
        },
        TweakItem {
            id: "game_dvr_off".to_string(),
            name: "Desactivar GameDVR (preservando Xbox Game Bar)".to_string(),
            category: "Gaming & Gráficos".to_string(),
            description: "Apaga la grabación continua en segundo plano sin desinstalar Game Bar.".to_string(),
            hardware_reason: "Seguro en Ryzen X3D e Intel Híbridos: preserva Core Parking e invitaciones de Xbox.".to_string(),
            impact_label: "+FPS / Menos Stutter".to_string(),
            applicability: TweakApplicability::Recommended,
            is_applied: game_dvr_off,
            has_rollback: has_rollback_entry("game_dvr_off"),
            requires_reboot: false,
            blocked_reason: None,
            extra_metric: None,
        },
        TweakItem {
            id: "game_mode_on".to_string(),
            name: "Activar Modo Juego de Windows".to_string(),
            category: "Gaming & Gráficos".to_string(),
            description: "Prioriza procesos de juego y pausa instalaciones automáticas de Windows Update mientras jugás.".to_string(),
            hardware_reason: "Colabora con el scheduler de Windows 11 en CPUs Ryzen e Intel actuales.".to_string(),
            impact_label: "Consistencia 1% Lows".to_string(),
            applicability: TweakApplicability::Recommended,
            is_applied: game_mode_on,
            has_rollback: has_rollback_entry("game_mode_on"),
            requires_reboot: false,
            blocked_reason: None,
            extra_metric: None,
        },
        TweakItem {
            id: "mouse_accel_off".to_string(),
            name: "Desactivar Aceleración de Mouse (Raw Pointer)".to_string(),
            category: "Gaming & Gráficos".to_string(),
            description: "Apaga 'Mejorar la precisión del puntero' para que la distancia en el mousepad sea 1:1 en juegos.".to_string(),
            hardware_reason: if is_laptop {
                "Opcional en Notebook: útil si usás mouse gamer, aunque algunos usuarios prefieren aceleración en touchpad.".to_string()
            } else {
                "Esencial en PC de escritorio para memoria muscular en shooters y escritorio.".to_string()
            },
            impact_label: "Precisión Aim 1:1".to_string(),
            applicability: if is_laptop {
                TweakApplicability::Optional
            } else {
                TweakApplicability::Recommended
            },
            is_applied: mouse_accel_off,
            has_rollback: has_rollback_entry("mouse_accel_off"),
            requires_reboot: false,
            blocked_reason: None,
            extra_metric: None,
        },
        TweakItem {
            id: "hibernation_off".to_string(),
            name: "Desactivar Hibernación (eliminar hiberfil.sys)".to_string(),
            category: "Sistema & Privacidad".to_string(),
            description: "Deshabilita la hibernación (powercfg /h off) y libera inmediatamente varios GB en el disco C:.".to_string(),
            hardware_reason: if is_laptop {
                "Bloqueado en Notebook: la hibernación protege la sesión cuando se agota la batería.".to_string()
            } else {
                "En PC de escritorio el archivo hiberfil.sys desperdicia entre 6 y 32 GB del SSD.".to_string()
            },
            impact_label: "Recupera Gigas en C:".to_string(),
            applicability: if is_laptop {
                TweakApplicability::Blocked
            } else if hiber_size.is_some() {
                TweakApplicability::Recommended
            } else {
                TweakApplicability::Optional
            },
            is_applied: hibernation_off,
            has_rollback: has_rollback_entry("hibernation_off"),
            requires_reboot: false,
            blocked_reason: if is_laptop {
                Some("Bloqueado en Notebook para conservar hibernación por batería baja.".to_string())
            } else {
                None
            },
            extra_metric: hiber_size.map(|gb| format!("Recupera {:.1} GB en C:", gb)),
        },
        TweakItem {
            id: "windows_ads_widgets_off".to_string(),
            name: "Desactivar Anuncios del Menú Inicio y Widgets".to_string(),
            category: "Sistema & Privacidad".to_string(),
            description: "Apaga sugerencias patrocinadas de ContentDeliveryManager y el botón Widgets en la barra de tareas.".to_string(),
            hardware_reason: "No destruye componentes del shell; reduce procesos web en segundo plano.".to_string(),
            impact_label: "Menos Ruido / RAM".to_string(),
            applicability: TweakApplicability::Optional,
            is_applied: ads_widgets_off,
            has_rollback: has_rollback_entry("windows_ads_widgets_off"),
            requires_reboot: false,
            blocked_reason: None,
            extra_metric: ads_widgets_metric,
        },
    ]
}

pub fn set_tweak_state(
    profile: &SystemProfile,
    tweak_id: &str,
    enable: bool,
) -> Result<TweakActionResult, String> {
    let is_laptop = profile.os.chassis == ChassisType::Laptop;
    if is_laptop
        && matches!(
            tweak_id,
            "usb_selective_suspend_off" | "pcie_aspm_off" | "hibernation_off"
        )
    {
        return Err("Este ajuste está bloqueado en Notebook para proteger la batería y el control térmico.".to_string());
    }

    if !enable && has_rollback_entry(tweak_id) {
        let msg = revert_rollback_entry(tweak_id)?;
        return Ok(TweakActionResult {
            tweak_id: tweak_id.to_string(),
            applied: false,
            message: msg,
        });
    }

    let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

    match tweak_id {
        "power_plan_balanced" => {
            if enable {
                let prev_guid = if profile.power_and_gaming.active_plan_guid.is_empty() {
                    BALANCED_GUID.to_string()
                } else {
                    profile.power_and_gaming.active_plan_guid.clone()
                };
                if prev_guid != BALANCED_GUID {
                    record_rollback_if_absent(RollbackEntry {
                        id: format!("rb_{}", tweak_id),
                        tweak_id: tweak_id.to_string(),
                        tweak_name: "Plan de Energía Equilibrado".to_string(),
                        category: "Energía & CPU".to_string(),
                        applied_at: now,
                        summary: format!("Plan anterior: {}", profile.power_and_gaming.active_plan_name),
                        action: RollbackActionKind::PowerPlan {
                            previous_guid: prev_guid,
                            previous_name: profile.power_and_gaming.active_plan_name.clone(),
                        },
                    })?;
                }
                let out = Command::new("powercfg")
                    .args(["/setactive", BALANCED_GUID])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                    .map_err(|e| format!("Error ejecutando powercfg: {}", e))?;
                if !out.status.success() {
                    return Err("No se pudo activar el plan Equilibrado.".to_string());
                }
                Ok(TweakActionResult {
                    tweak_id: tweak_id.to_string(),
                    applied: true,
                    message: "Plan Equilibrado activado correctamente.".to_string(),
                })
            } else {
                Ok(TweakActionResult {
                    tweak_id: tweak_id.to_string(),
                    applied: false,
                    message: "No había un plan previo distinto guardado en el historial.".to_string(),
                })
            }
        }
        "usb_selective_suspend_off" => {
            let scheme = if profile.power_and_gaming.active_plan_guid.is_empty() {
                BALANCED_GUID.to_string()
            } else {
                profile.power_and_gaming.active_plan_guid.clone()
            };
            let prev = query_powercfg_ac_value(&scheme, USB_SUBGROUP, USB_SELECTIVE_SUSPEND).unwrap_or(1);
            let target_val = if enable { "0" } else { "1" };
            if enable {
                record_rollback_if_absent(RollbackEntry {
                    id: format!("rb_{}", tweak_id),
                    tweak_id: tweak_id.to_string(),
                    tweak_name: "Suspensión Selectiva USB Off".to_string(),
                    category: "Energía & CPU".to_string(),
                    applied_at: now,
                    summary: format!("Valor AC anterior: {}", prev),
                    action: RollbackActionKind::PowerSubSetting {
                        scheme_guid: scheme.clone(),
                        subgroup_guid: USB_SUBGROUP.to_string(),
                        setting_guid: USB_SELECTIVE_SUSPEND.to_string(),
                        previous_ac_value: prev,
                    },
                })?;
            }
            let out = Command::new("powercfg")
                .args([
                    "/setacvalueindex",
                    &scheme,
                    USB_SUBGROUP,
                    USB_SELECTIVE_SUSPEND,
                    target_val,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Error ejecutando powercfg: {}", e))?;
            if !out.status.success() {
                return Err("No se pudo cambiar la suspensión selectiva USB.".to_string());
            }
            let _ = Command::new("powercfg")
                .args(["/setactive", &scheme])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            Ok(TweakActionResult {
                tweak_id: tweak_id.to_string(),
                applied: enable,
                message: if enable {
                    "Suspensión selectiva USB desactivada en corriente alterna.".to_string()
                } else {
                    "Suspensión selectiva USB reactivada.".to_string()
                },
            })
        }
        "pcie_aspm_off" => {
            let scheme = if profile.power_and_gaming.active_plan_guid.is_empty() {
                BALANCED_GUID.to_string()
            } else {
                profile.power_and_gaming.active_plan_guid.clone()
            };
            let prev = query_powercfg_ac_value(&scheme, PCIE_SUBGROUP, PCIE_ASPM).unwrap_or(1);
            let target_val = if enable { "0" } else { "1" };
            if enable {
                record_rollback_if_absent(RollbackEntry {
                    id: format!("rb_{}", tweak_id),
                    tweak_id: tweak_id.to_string(),
                    tweak_name: "PCIe ASPM Off".to_string(),
                    category: "Energía & CPU".to_string(),
                    applied_at: now,
                    summary: format!("Valor AC anterior: {}", prev),
                    action: RollbackActionKind::PowerSubSetting {
                        scheme_guid: scheme.clone(),
                        subgroup_guid: PCIE_SUBGROUP.to_string(),
                        setting_guid: PCIE_ASPM.to_string(),
                        previous_ac_value: prev,
                    },
                })?;
            }
            let out = Command::new("powercfg")
                .args(["/setacvalueindex", &scheme, PCIE_SUBGROUP, PCIE_ASPM, target_val])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Error ejecutando powercfg: {}", e))?;
            if !out.status.success() {
                return Err("No se pudo modificar PCIe ASPM.".to_string());
            }
            let _ = Command::new("powercfg")
                .args(["/setactive", &scheme])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            Ok(TweakActionResult {
                tweak_id: tweak_id.to_string(),
                applied: enable,
                message: if enable {
                    "PCIe ASPM desactivado en Desktop.".to_string()
                } else {
                    "PCIe ASPM reactivado.".to_string()
                },
            })
        }
        "game_dvr_off" => {
            let keys = [
                (r"System\GameConfigStore", "GameDVR_Enabled"),
                (r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled"),
                (r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "HistoricalCaptureEnabled"),
            ];
            if enable {
                let backups = keys
                    .iter()
                    .map(|(sk, vn)| backup_reg_dword("HKCU", HKEY_CURRENT_USER, sk, vn))
                    .collect();
                record_rollback_if_absent(RollbackEntry {
                    id: format!("rb_{}", tweak_id),
                    tweak_id: tweak_id.to_string(),
                    tweak_name: "Desactivar GameDVR".to_string(),
                    category: "Gaming & Gráficos".to_string(),
                    applied_at: now,
                    summary: "Backup previo de claves GameDVR (Game Bar preservada)".to_string(),
                    action: RollbackActionKind::RegistryBatch { items: backups },
                })?;
            }
            let val = if enable { 0 } else { 1 };
            for (sk, vn) in keys {
                write_reg_dword(HKEY_CURRENT_USER, sk, vn, val)?;
            }
            Ok(TweakActionResult {
                tweak_id: tweak_id.to_string(),
                applied: enable,
                message: if enable {
                    "GameDVR desactivado manteniendo Xbox Game Bar intacto.".to_string()
                } else {
                    "GameDVR reactivado.".to_string()
                },
            })
        }
        "game_mode_on" => {
            if enable {
                let backups = vec![backup_reg_dword(
                    "HKCU",
                    HKEY_CURRENT_USER,
                    r"Software\Microsoft\GameBar",
                    "AutoGameModeEnabled",
                )];
                record_rollback_if_absent(RollbackEntry {
                    id: format!("rb_{}", tweak_id),
                    tweak_id: tweak_id.to_string(),
                    tweak_name: "Modo Juego de Windows".to_string(),
                    category: "Gaming & Gráficos".to_string(),
                    applied_at: now,
                    summary: "Backup previo de AutoGameModeEnabled".to_string(),
                    action: RollbackActionKind::RegistryBatch { items: backups },
                })?;
            }
            write_reg_dword(
                HKEY_CURRENT_USER,
                r"Software\Microsoft\GameBar",
                "AutoGameModeEnabled",
                if enable { 1 } else { 0 },
            )?;
            Ok(TweakActionResult {
                tweak_id: tweak_id.to_string(),
                applied: enable,
                message: if enable {
                    "Modo Juego activado.".to_string()
                } else {
                    "Modo Juego desactivado.".to_string()
                },
            })
        }
        "mouse_accel_off" => {
            let subkey = r"Control Panel\Mouse";
            if enable {
                let backups = vec![
                    backup_reg_string("HKCU", HKEY_CURRENT_USER, subkey, "MouseSpeed"),
                    backup_reg_string("HKCU", HKEY_CURRENT_USER, subkey, "MouseThreshold1"),
                    backup_reg_string("HKCU", HKEY_CURRENT_USER, subkey, "MouseThreshold2"),
                ];
                record_rollback_if_absent(RollbackEntry {
                    id: format!("rb_{}", tweak_id),
                    tweak_id: tweak_id.to_string(),
                    tweak_name: "Aceleración de Mouse Off".to_string(),
                    category: "Gaming & Gráficos".to_string(),
                    applied_at: now,
                    summary: "Backup de MouseSpeed / Threshold1 / Threshold2".to_string(),
                    action: RollbackActionKind::RegistryBatch { items: backups },
                })?;
            }
            let (s, t1, t2) = if enable {
                ("0", "0", "0")
            } else {
                ("1", "6", "10")
            };
            write_reg_string(HKEY_CURRENT_USER, subkey, "MouseSpeed", s)?;
            write_reg_string(HKEY_CURRENT_USER, subkey, "MouseThreshold1", t1)?;
            write_reg_string(HKEY_CURRENT_USER, subkey, "MouseThreshold2", t2)?;

            let spi_script = if enable {
                r#"Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class MouseSpi { [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint uiAction, uint uiParam, int[] pvParam, uint fWinIni); }' -ErrorAction SilentlyContinue; $p = [int[]](0,0,0); [MouseSpi]::SystemParametersInfo(4, 0, $p, 3) | Out-Null"#
            } else {
                r#"Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class MouseSpi { [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint uiAction, uint uiParam, int[] pvParam, uint fWinIni); }' -ErrorAction SilentlyContinue; $p = [int[]](6,10,1); [MouseSpi]::SystemParametersInfo(4, 0, $p, 3) | Out-Null"#
            };
            let _ = run_powershell(spi_script);

            Ok(TweakActionResult {
                tweak_id: tweak_id.to_string(),
                applied: enable,
                message: if enable {
                    "Aceleración de mouse desactivada en vivo (1:1).".to_string()
                } else {
                    "Precisión mejorada del puntero restaurada.".to_string()
                },
            })
        }
        "hibernation_off" => {
            let was_enabled = hiberfil_size_gb().is_some()
                || read_reg_dword(
                    HKEY_LOCAL_MACHINE,
                    r"SYSTEM\CurrentControlSet\Control\Power",
                    "HibernateEnabled",
                )
                .unwrap_or(1)
                    != 0;
            if enable {
                record_rollback_if_absent(RollbackEntry {
                    id: format!("rb_{}", tweak_id),
                    tweak_id: tweak_id.to_string(),
                    tweak_name: "Desactivar Hibernación".to_string(),
                    category: "Sistema & Privacidad".to_string(),
                    applied_at: now,
                    summary: format!("Hibernación previa: {}", if was_enabled { "Activa" } else { "Inactiva" }),
                    action: RollbackActionKind::Hibernation { was_enabled },
                })?;
            }
            let arg = if enable { "off" } else { "on" };
            let out = Command::new("powercfg")
                .args(["/h", arg])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| format!("Error ejecutando powercfg /h: {}", e))?;
            if !out.status.success() {
                return Err("No se pudo cambiar el estado de hibernación (requiere permisos de administrador).".to_string());
            }
            Ok(TweakActionResult {
                tweak_id: tweak_id.to_string(),
                applied: enable,
                message: if enable {
                    "Hibernación desactivada y archivo hiberfil.sys eliminado.".to_string()
                } else {
                    "Hibernación reactivada.".to_string()
                },
            })
        }
        "windows_ads_widgets_off" => {
            let cdm = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
            let adv = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
            let dsh = r"SOFTWARE\Policies\Microsoft\Dsh";
            let ad_items = [
                (cdm, "SubscribedContent-338388Enabled"),
                (cdm, "SubscribedContent-338389Enabled"),
                (cdm, "SubscribedContent-353694Enabled"),
                (cdm, "SubscribedContent-353696Enabled"),
                (cdm, "SystemPaneSuggestionsEnabled"),
                (cdm, "SoftLandingEnabled"),
                (adv, "Start_IrisRecommendations"),
                (adv, "ShowSyncProviderNotifications"),
            ];

            if enable {
                let mut backups: Vec<RegistryBackupItem> = ad_items
                    .iter()
                    .map(|(sk, vn)| backup_reg_dword("HKCU", HKEY_CURRENT_USER, sk, vn))
                    .collect();

                for (sk, vn) in ad_items {
                    write_reg_dword(HKEY_CURRENT_USER, sk, vn, 0)?;
                }

                // Windows 11 23H2/24H2 UCPD driver can deny writes to HKCU\...\Advanced\TaskbarDa;
                // capture backups only for keys that actually succeed and fall back to official HKLM Dsh policy.
                let taskbar_backup = backup_reg_dword("HKCU", HKEY_CURRENT_USER, adv, "TaskbarDa");
                let taskbar_ok = write_reg_dword(HKEY_CURRENT_USER, adv, "TaskbarDa", 0).is_ok();
                let mut policy_ok = false;

                if taskbar_ok {
                    backups.push(taskbar_backup);
                } else {
                    let dsh_backup =
                        backup_reg_dword("HKLM", HKEY_LOCAL_MACHINE, dsh, "AllowNewsAndInterests");
                    if write_reg_dword(HKEY_LOCAL_MACHINE, dsh, "AllowNewsAndInterests", 0).is_ok()
                    {
                        backups.push(dsh_backup);
                        policy_ok = true;
                    }
                }

                record_rollback_if_absent(RollbackEntry {
                    id: format!("rb_{}", tweak_id),
                    tweak_id: tweak_id.to_string(),
                    tweak_name: "Anuncios y Widgets Off".to_string(),
                    category: "Sistema & Privacidad".to_string(),
                    applied_at: now,
                    summary: if taskbar_ok {
                        "Backup de ContentDeliveryManager y TaskbarDa".to_string()
                    } else if policy_ok {
                        "Backup de ContentDeliveryManager y política Dsh".to_string()
                    } else {
                        "Backup de anuncios ContentDeliveryManager".to_string()
                    },
                    action: RollbackActionKind::RegistryBatch { items: backups },
                })?;

                let message = if taskbar_ok {
                    "Anuncios del menú Inicio y Widgets desactivados.".to_string()
                } else if policy_ok {
                    "Anuncios del menú Inicio y Widgets desactivados (vía política oficial de Windows; reiniciá el Explorador o sesión para aplicar el botón Widgets).".to_string()
                } else {
                    "Anuncios del menú Inicio desactivados. Windows 11 protege el registro de Widgets: ejecutá TunigPulse como Administrador para aplicar la política oficial o desactivalo en Configuración → Barra de tareas → Widgets.".to_string()
                };

                Ok(TweakActionResult {
                    tweak_id: tweak_id.to_string(),
                    applied: true,
                    message,
                })
            } else {
                for (sk, vn) in ad_items {
                    write_reg_dword(HKEY_CURRENT_USER, sk, vn, 1)?;
                }
                let _ = write_reg_dword(HKEY_CURRENT_USER, adv, "TaskbarDa", 1);
                delete_reg_value(HKEY_LOCAL_MACHINE, dsh, "AllowNewsAndInterests");
                Ok(TweakActionResult {
                    tweak_id: tweak_id.to_string(),
                    applied: false,
                    message: "Sugerencias y Widgets restaurados.".to_string(),
                })
            }
        }
        _ => Err(format!("Tweak desconocido: {}", tweak_id)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        CpuProfile, CpuVendor, MotherboardProfile, OsProfile, PowerAndGamingConfig, RamProfile,
        SystemProfile,
    };

    fn sample_profile(arch: CpuArchClass, chassis: ChassisType) -> SystemProfile {
        SystemProfile {
            scanned_at: "2026-11-30 12:00:00".to_string(),
            cpu: CpuProfile {
                name: "Test CPU".to_string(),
                vendor: CpuVendor::Amd,
                arch_class: arch,
                physical_cores: 8,
                logical_cores: 16,
                base_clock_mhz: 4200,
                socket: "AM5".to_string(),
                l2_cache_kb: 8192,
                l3_cache_kb: 98304,
                virtualization_enabled: Some(true),
                amd_chipset_driver_ok: Some(true),
                amd_3dvcache_service_running: Some(true),
            },
            motherboard: MotherboardProfile {
                manufacturer: "MSI".to_string(),
                product: "MAG B650".to_string(),
                bios_vendor: "AMI".to_string(),
                bios_version: "1.0".to_string(),
                bios_date: "2025-01-01".to_string(),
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
            gpus: vec![],
            disks: vec![],
            monitors: vec![],
            audio_devices: vec![],
            power_and_gaming: PowerAndGamingConfig {
                active_plan_guid: BALANCED_GUID.to_string(),
                active_plan_name: "Equilibrado".to_string(),
                plan_kind: "Balanced".to_string(),
                game_mode_enabled: true,
                game_dvr_background_recording: false,
                hags_enabled: Some(true),
                vbs_enabled: Some(false),
                pagefile_on_hdd_when_ssd_exists: false,
                pagefile_locations: vec![],
                startup_app_count: 3,
            },
            os: OsProfile {
                os_name: "Windows".to_string(),
                os_version: "Windows 11".to_string(),
                build_number: "26100".to_string(),
                hostname: "TEST-PC".to_string(),
                uptime_hours: 1.0,
                chassis,
                minidumps: vec![],
            },
        }
    }

    #[test]
    fn laptop_blocks_desktop_only_tweaks() {
        let profile = sample_profile(CpuArchClass::IntelHybrid, ChassisType::Laptop);
        let tweaks = get_tweaks_list(&profile);
        let usb = tweaks.iter().find(|t| t.id == "usb_selective_suspend_off").unwrap();
        let pcie = tweaks.iter().find(|t| t.id == "pcie_aspm_off").unwrap();
        let hiber = tweaks.iter().find(|t| t.id == "hibernation_off").unwrap();
        assert_eq!(usb.applicability, TweakApplicability::Blocked);
        assert_eq!(pcie.applicability, TweakApplicability::Blocked);
        assert_eq!(hiber.applicability, TweakApplicability::Blocked);
    }

    #[test]
    fn ryzen_x3d_recommends_balanced_plan() {
        let profile = sample_profile(CpuArchClass::AmdRyzenX3DDualCcd, ChassisType::Desktop);
        let tweaks = get_tweaks_list(&profile);
        let plan = tweaks.iter().find(|t| t.id == "power_plan_balanced").unwrap();
        assert_eq!(plan.applicability, TweakApplicability::Recommended);
    }

    #[test]
    fn powercfg_ac_hex_parser_handles_spanish_locale() {
        let spanish_output = r#"
GUID de plan de energía: 381b4222-f694-41f0-9685-ff5bb260df2e  (Equilibrado)
  GUID de subgrupo: 2a737441-1930-4402-8d77-b2bebba308a3  (Configuración de USB)
    GUID de configuración de energía: 48e6b7a6-50f5-4782-a5d4-53bb8f07e226  (Configuración de suspensión selectiva de USB)
      Índice de configuración de energía CA actual: 0x00000000
      Índice de configuración de energía CC actual: 0x00000001
"#;
        assert_eq!(parse_powercfg_ac_hex(spanish_output), Some(0));
    }

    #[test]
    fn ads_widgets_state_handles_ucpd_policy_and_standard_user() {
        assert_eq!(
            evaluate_ads_widgets_state(0, 0, false, false),
            (true, Some("Anuncios Off · Widgets Off".to_string()))
        );
        assert_eq!(
            evaluate_ads_widgets_state(0, 1, true, false),
            (true, Some("Anuncios Off · Widgets Off (Política)".to_string()))
        );
        assert_eq!(
            evaluate_ads_widgets_state(0, 1, false, true),
            (true, Some("Anuncios Off · Widgets requiere Admin".to_string()))
        );
        assert_eq!(
            evaluate_ads_widgets_state(0, 1, false, false),
            (false, Some("Anuncios Off · Widgets activo".to_string()))
        );
        assert_eq!(evaluate_ads_widgets_state(1, 1, false, false), (false, None));
    }
}

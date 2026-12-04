use crate::models::ChassisType;
use crate::powershell::{run_powershell, run_powershell_with_timeout};
use crate::security::{
    has_rollback_entry, record_rollback_if_absent, revert_rollback_entry, RegistryBackupItem,
    RollbackActionKind, RollbackEntry,
};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BloatTier {
    SafeBloat,
    OptionalApp,
    OemDetected,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BloatItem {
    pub id: String,
    pub package_name: String,
    pub display_name: String,
    pub tier: BloatTier,
    pub category: String,
    pub description: String,
    pub safety_note: String,
    pub blocked_reason: Option<String>,
    pub installed: bool,
    pub winget_id: Option<String>,
    pub oem_guidance: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatScanState {
    pub safe_items: Vec<BloatItem>,
    pub optional_items: Vec<BloatItem>,
    pub oem_items: Vec<BloatItem>,
    pub anti_reinstall_enabled: bool,
    pub has_anti_reinstall_rollback: bool,
    pub onedrive_folders_redirected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebloatActionResult {
    pub removed: Vec<String>,
    pub failed: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WingetUpgradeItem {
    pub name: String,
    pub id: String,
    pub installed_version: String,
    pub available_version: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WingetUpgradeResult {
    pub updated_ids: Vec<String>,
    pub failed_ids: Vec<String>,
    pub output_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EssentialAppItem {
    pub winget_id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EssentialInstallResult {
    pub installed_ids: Vec<String>,
    pub failed_ids: Vec<String>,
    pub summary: String,
}

struct EssentialAppSpec {
    winget_id: &'static str,
    name: &'static str,
    category: &'static str,
    description: &'static str,
    match_needle: &'static str,
}

const CURATED_ESSENTIALS: &[EssentialAppSpec] = &[
    EssentialAppSpec {
        winget_id: "Discord.Discord",
        name: "Discord",
        category: "Comunicación",
        description: "Chat de voz, pantalla compartida y servidores.",
        match_needle: "discord",
    },
    EssentialAppSpec {
        winget_id: "Valve.Steam",
        name: "Steam",
        category: "Gaming",
        description: "Plataforma principal de juegos en PC.",
        match_needle: "steam",
    },
    EssentialAppSpec {
        winget_id: "OBSProject.OBSStudio",
        name: "OBS Studio",
        category: "Streaming",
        description: "Grabación de gameplay y transmisión sin bloat.",
        match_needle: "obs studio",
    },
    EssentialAppSpec {
        winget_id: "7zip.7zip",
        name: "7-Zip",
        category: "Utilidad",
        description: "Descompresor liviano y open-source (.zip, .rar, .7z).",
        match_needle: "7-zip",
    },
    EssentialAppSpec {
        winget_id: "VideoLAN.VLC",
        name: "VLC Media Player",
        category: "Multimedia",
        description: "Reproductor universal que abre cualquier formato de video.",
        match_needle: "vlc media player",
    },
    EssentialAppSpec {
        winget_id: "Microsoft.VCRedist.2015+.x64",
        name: "Visual C++ 2015–2022 (x64)",
        category: "Runtime",
        description: "Librería obligatoria para evitar errores de DLL al abrir juegos.",
        match_needle: "visual c++ 2015",
    },
    EssentialAppSpec {
        winget_id: "ShareX.ShareX",
        name: "ShareX",
        category: "Capturas",
        description: "Capturas de pantalla, GIFs rápidos y recortes.",
        match_needle: "sharex",
    },
    EssentialAppSpec {
        winget_id: "Rem0o.FanControl",
        name: "FanControl",
        category: "Hardware",
        description: "Control liviano de curvas de ventiladores sin suites pesadas OEM.",
        match_needle: "fancontrol",
    },
    EssentialAppSpec {
        winget_id: "LibreHardwareMonitor.LibreHardwareMonitor",
        name: "LibreHardwareMonitor",
        category: "Sensores",
        description: "Lectura WMI detallada de temperaturas CPU/VRM compatible con TunigPulse.",
        match_needle: "librehardwaremonitor",
    },
    EssentialAppSpec {
        winget_id: "Notepad++.Notepad++",
        name: "Notepad++",
        category: "Utilidad",
        description: "Editor de texto y configs rápido sin telemetría.",
        match_needle: "notepad++",
    },
];

struct CuratedBloatSpec {
    id: &'static str,
    package_name: &'static str,
    display_name: &'static str,
    tier: BloatTier,
    category: &'static str,
    description: &'static str,
    safety_note: &'static str,
    winget_id: Option<&'static str>,
}

const CURATED_BLOAT: &[CuratedBloatSpec] = &[
    // Tier 1: Safe Bloat
    CuratedBloatSpec {
        id: "clipchamp",
        package_name: "Clipchamp.Clipchamp",
        display_name: "Microsoft Clipchamp",
        tier: BloatTier::SafeBloat,
        category: "Bloat Windows",
        description: "Editor de video preinstalado por Microsoft.",
        safety_note: "100% seguro de quitar y reinstalable desde Store.",
        winget_id: Some("9P1J8S7CCWWT"),
    },
    CuratedBloatSpec {
        id: "bing_news",
        package_name: "Microsoft.BingNews",
        display_name: "Microsoft Noticias (Bing News)",
        tier: BloatTier::SafeBloat,
        category: "Bloat Windows",
        description: "App de noticias integrada.",
        safety_note: "Sin impacto en el sistema.",
        winget_id: Some("9WZDNCRFHVFW"),
    },
    CuratedBloatSpec {
        id: "bing_weather",
        package_name: "Microsoft.BingWeather",
        display_name: "El Tiempo (Bing Weather)",
        tier: BloatTier::SafeBloat,
        category: "Bloat Windows",
        description: "App de clima preinstalada.",
        safety_note: "Sin impacto en el sistema.",
        winget_id: Some("9WZDNCRFJ3Q2"),
    },
    CuratedBloatSpec {
        id: "gethelp",
        package_name: "Microsoft.GetHelp",
        display_name: "Obtener Ayuda (Get Help)",
        tier: BloatTier::SafeBloat,
        category: "Bloat Windows",
        description: "Asistente de soporte web de Microsoft.",
        safety_note: "Sin dependencias del sistema.",
        winget_id: None,
    },
    CuratedBloatSpec {
        id: "tips",
        package_name: "Microsoft.Getstarted",
        display_name: "Sugerencias / Tips",
        tier: BloatTier::SafeBloat,
        category: "Bloat Windows",
        description: "Tutoriales iniciales de Windows.",
        safety_note: "100% seguro de quitar.",
        winget_id: None,
    },
    CuratedBloatSpec {
        id: "solitaire",
        package_name: "Microsoft.MicrosoftSolitaireCollection",
        display_name: "Microsoft Solitaire Collection",
        tier: BloatTier::SafeBloat,
        category: "Juegos Promo",
        description: "Colección de solitario preinstalada con anuncios.",
        safety_note: "Reinstalable desde Store.",
        winget_id: Some("9WZDNCRFHWD2"),
    },
    CuratedBloatSpec {
        id: "people",
        package_name: "Microsoft.People",
        display_name: "Contactos (People)",
        tier: BloatTier::SafeBloat,
        category: "Bloat Windows",
        description: "Agenda de contactos legacy.",
        safety_note: "Sin impacto en el sistema.",
        winget_id: None,
    },
    CuratedBloatSpec {
        id: "power_automate",
        package_name: "Microsoft.PowerAutomateDesktop",
        display_name: "Power Automate Desktop",
        tier: BloatTier::SafeBloat,
        category: "Bloat Windows",
        description: "Automatizador empresarial preinstalado en Windows 11.",
        safety_note: "100% seguro de quitar si no lo usás.",
        winget_id: Some("9NFTCH6J7FHV"),
    },
    CuratedBloatSpec {
        id: "feedback_hub",
        package_name: "Microsoft.WindowsFeedbackHub",
        display_name: "Centro de Opiniones",
        tier: BloatTier::SafeBloat,
        category: "Telemetría / Apps",
        description: "App de envío de feedback a Microsoft.",
        safety_note: "Sin dependencias críticas.",
        winget_id: Some("9NBLGGH4R32N"),
    },
    CuratedBloatSpec {
        id: "maps",
        package_name: "Microsoft.WindowsMaps",
        display_name: "Mapas de Windows",
        tier: BloatTier::SafeBloat,
        category: "Bloat Windows",
        description: "App de mapas offline.",
        safety_note: "Sin impacto en el sistema.",
        winget_id: Some("9WZDNCRDTBVB"),
    },
    CuratedBloatSpec {
        id: "cortana",
        package_name: "Microsoft.549981C3F5F10",
        display_name: "Cortana (Legacy)",
        tier: BloatTier::SafeBloat,
        category: "Bloat Windows",
        description: "Asistente legado descontinuado.",
        safety_note: "100% seguro de quitar.",
        winget_id: None,
    },
    CuratedBloatSpec {
        id: "teams_personal",
        package_name: "MicrosoftTeams",
        display_name: "Microsoft Teams (Personal)",
        tier: BloatTier::SafeBloat,
        category: "Comunicación",
        description: "Cliente Chat/Teams preinstalado en Windows 11.",
        safety_note: "No afecta si usás Discord o Teams laboral.",
        winget_id: None,
    },
    CuratedBloatSpec {
        id: "tiktok_stub",
        package_name: "BytedancePte.Ltd.TikTok",
        display_name: "TikTok (Promo)",
        tier: BloatTier::SafeBloat,
        category: "Promo",
        description: "Acceso/app promocional preinstalada.",
        safety_note: "100% seguro.",
        winget_id: None,
    },
    CuratedBloatSpec {
        id: "instagram_stub",
        package_name: "Facebook.InstagramBeta",
        display_name: "Instagram (Promo)",
        tier: BloatTier::SafeBloat,
        category: "Promo",
        description: "App promocional preinstalada.",
        safety_note: "100% seguro.",
        winget_id: None,
    },
    CuratedBloatSpec {
        id: "disney_stub",
        package_name: "Disney.37853FC22B2CE",
        display_name: "Disney+ (Promo)",
        tier: BloatTier::SafeBloat,
        category: "Promo",
        description: "App promocional preinstalada.",
        safety_note: "100% seguro.",
        winget_id: None,
    },
    CuratedBloatSpec {
        id: "linkedin_stub",
        package_name: "7EE7776C.LinkedInforWindows",
        display_name: "LinkedIn (Promo)",
        tier: BloatTier::SafeBloat,
        category: "Promo",
        description: "App promocional preinstalada.",
        safety_note: "100% seguro.",
        winget_id: None,
    },
    // Tier 2: Optional Apps
    CuratedBloatSpec {
        id: "phone_link",
        package_name: "Microsoft.YourPhone",
        display_name: "Enlace Móvil (Phone Link)",
        tier: BloatTier::OptionalApp,
        category: "Opcional",
        description: "Sincroniza notificaciones y llamadas de Android/iPhone en segundo plano.",
        safety_note: "Opcional: quitalo solo si no vinculás el celular a la PC.",
        winget_id: Some("9NMPJ99VJBWV"),
    },
    CuratedBloatSpec {
        id: "outlook_new",
        package_name: "Microsoft.OutlookForWindows",
        display_name: "Outlook (Nuevo)",
        tier: BloatTier::OptionalApp,
        category: "Opcional",
        description: "Cliente de correo web-wrapper preinstalado.",
        safety_note: "Reinstalable desde Store.",
        winget_id: Some("9NRX63209R7B"),
    },
    CuratedBloatSpec {
        id: "dev_home",
        package_name: "Microsoft.Windows.DevHome",
        display_name: "Dev Home",
        tier: BloatTier::OptionalApp,
        category: "Opcional",
        description: "Panel para desarrolladores incluido en Windows 11.",
        safety_note: "Reinstalable desde Store.",
        winget_id: Some("9N8MHTPHNGZ7"),
    },
    CuratedBloatSpec {
        id: "sticky_notes",
        package_name: "Microsoft.MicrosoftStickyNotes",
        display_name: "Notas Rápidas (Sticky Notes)",
        tier: BloatTier::OptionalApp,
        category: "Opcional",
        description: "Notas adhesivas de escritorio.",
        safety_note: "Quitar solo si no tenés notas guardadas ahí.",
        winget_id: Some("9NBLGGH4QGHW"),
    },
    CuratedBloatSpec {
        id: "sound_recorder",
        package_name: "Microsoft.WindowsSoundRecorder",
        display_name: "Grabadora de Sonidos",
        tier: BloatTier::OptionalApp,
        category: "Opcional",
        description: "Grabadora básica de audio de Windows.",
        safety_note: "Reinstalable desde Store.",
        winget_id: Some("9WZDNCRFHWKN"),
    },
];

pub fn is_red_list_package(pkg: &str) -> bool {
    let lower = pkg.to_lowercase();
    let protected = [
        "microsoft.windowsstore",
        "microsoft.desktopappinstaller",
        "microsoft.edgewebview2runtime",
        "microsoft.xboxgamingoverlay",
        "microsoft.xboxidentityprovider",
        "microsoft.gamingservices",
        "microsoft.vclibs",
        "microsoft.ui.xaml",
        "microsoft.net.native",
        "microsoft.hevcvideoextension",
        "microsoft.vp9videoextensions",
        "microsoft.av1videoextension",
        "microsoft.webpimageextension",
        "microsoft.sechealthui",
        "microsoft.windowscalculator",
        "microsoft.windowsnotepad",
        "microsoft.screensketch",
        "microsoft.windowsterminal",
        "microsoft.windows.photos",
        "microsoft.gamingapp",
        "microsoft.storepurchaseapp",
        "microsoft.xbox.tcui",
        "microsoft.xboxspeechtotextoverlay",
    ];
    protected.iter().any(|p| lower == *p || lower.starts_with(p))
}

fn read_reg_dword(subkey: &str, value_name: &str) -> Option<u32> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(subkey)
        .ok()?
        .get_value::<u32, _>(value_name)
        .ok()
}

fn read_reg_string(subkey: &str, value_name: &str) -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(subkey)
        .ok()?
        .get_value::<String, _>(value_name)
        .ok()
}

fn write_reg_dword(subkey: &str, value_name: &str, val: u32) -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(subkey)
        .map_err(|e| format!("Error abriendo {}: {}", subkey, e))?;
    key.set_value(value_name, &val)
        .map_err(|e| format!("Error escribiendo {}: {}", value_name, e))
}

pub fn are_user_folders_in_onedrive() -> bool {
    let usf = r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders";
    for val_name in ["Desktop", "Personal"] {
        if let Some(p) = read_reg_string(usf, val_name) {
            if p.to_lowercase().contains("\\onedrive") {
                return true;
            }
        }
    }
    false
}

fn installed_win32_display_names() -> Vec<String> {
    let mut names = Vec::new();
    let paths = [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    ];
    for (root, path) in paths {
        if let Ok(key) = RegKey::predef(root).open_subkey(path) {
            for sub in key.enum_keys().filter_map(Result::ok) {
                if let Ok(sk) = key.open_subkey(&sub) {
                    if let Ok(dn) = sk.get_value::<String, _>("DisplayName") {
                        names.push(dn);
                    }
                }
            }
        }
    }
    names
}

pub fn scan_debloat_state(chassis: ChassisType) -> Result<DebloatScanState, String> {
    let appx_raw = run_powershell(
        "@(Get-AppxPackage | Select-Object -ExpandProperty Name) | ConvertTo-Json -Compress",
    )
    .unwrap_or_else(|_| "[]".to_string());

    let installed_appx: HashSet<String> = if appx_raw.starts_with('[') {
        serde_json::from_str::<Vec<String>>(&appx_raw)
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.to_lowercase())
            .collect()
    } else if let Ok(single) = serde_json::from_str::<String>(&appx_raw) {
        [single.to_lowercase()].into_iter().collect()
    } else {
        HashSet::new()
    };

    let win32_names = installed_win32_display_names();
    let onedrive_installed = win32_names
        .iter()
        .any(|n| n.to_lowercase().contains("microsoft onedrive"));
    let onedrive_redirected = are_user_folders_in_onedrive();

    let mut safe_items = Vec::new();
    let mut optional_items = Vec::new();

    for spec in CURATED_BLOAT {
        if is_red_list_package(spec.package_name) {
            continue;
        }
        let installed = installed_appx.contains(&spec.package_name.to_lowercase());
        let item = BloatItem {
            id: spec.id.to_string(),
            package_name: spec.package_name.to_string(),
            display_name: spec.display_name.to_string(),
            tier: spec.tier,
            category: spec.category.to_string(),
            description: spec.description.to_string(),
            safety_note: spec.safety_note.to_string(),
            blocked_reason: None,
            installed,
            winget_id: spec.winget_id.map(|s| s.to_string()),
            oem_guidance: None,
        };
        match spec.tier {
            BloatTier::SafeBloat => safe_items.push(item),
            BloatTier::OptionalApp => optional_items.push(item),
            BloatTier::OemDetected => {}
        }
    }

    // Add OneDrive as special Tier 2 item with Sync Guard
    optional_items.push(BloatItem {
        id: "onedrive".to_string(),
        package_name: "Microsoft.OneDrive".to_string(),
        display_name: "Microsoft OneDrive".to_string(),
        tier: BloatTier::OptionalApp,
        category: "Sync / Nube".to_string(),
        description: "Cliente de sincronización en la nube preinstalado con Windows.".to_string(),
        safety_note: "Chequea primero que Escritorio y Documentos no estén dentro de \\OneDrive\\.".to_string(),
        blocked_reason: if onedrive_redirected {
            Some("BLOQUEADO: Tus carpetas Escritorio o Documentos apuntan dentro de OneDrive (donde muchos juegos guardan partidas). Desvinculá primero desde OneDrive -> Configuración.".to_string())
        } else {
            None
        },
        installed: onedrive_installed,
        winget_id: Some("Microsoft.OneDrive".to_string()),
        oem_guidance: None,
    });

    // Tier 3: Hardware-Aware OEM & Antivirus Detector (read-only guidance)
    let is_laptop = chassis == ChassisType::Laptop;
    let oem_signatures = [
        (
            "mcafee",
            "McAfee",
            "Antivirus OEM",
            "Consume RAM/CPU innecesaria. Conviene desinstalarlo desde Panel de Control y usar Windows Defender.",
        ),
        (
            "norton",
            "Norton",
            "Antivirus OEM",
            "Suite pesada en segundo plano. Windows Defender ya protege sin afectar FPS.",
        ),
        (
            "avast",
            "Avast",
            "Antivirus",
            "Suele generar avisos falsos y procesos pesados; Windows Defender es más liviano.",
        ),
        (
            "armoury crate",
            "ASUS Armoury Crate",
            "Suite OEM",
            if is_laptop {
                "En Notebook ASUS controla ventiladores y MUX Switch: si lo quitás, instalá primero la alternativa liviana G-Helper."
            } else {
                "En Desktop sus servicios en segundo plano suelen causar stuttering; podés reemplazarlo por FanControl / OpenRGB si solo lo usás para RGB/fans."
            },
        ),
        (
            "msi center",
            "MSI Center",
            "Suite OEM",
            if is_laptop {
                "En Notebook MSI controla perfiles térmicos y ventilación. Desinstalar con precaución."
            } else {
                "En Desktop suele correr varios servicios pesados; si no usás Mystic Light, conviene mantenerlo desactivado o usar OpenRGB."
            },
        ),
        (
            "gigabyte control center",
            "Gigabyte Control Center",
            "Suite OEM",
            "Suite de motherboard/GPU; asegurate de no depender de ella para curvas de ventiladores antes de quitarla.",
        ),
        (
            "lenovo vantage",
            "Lenovo Vantage",
            "Suite OEM",
            "En notebooks Lenovo gestiona límite de carga de batería y modos térmicos; en Lenovo podés reemplazarlo por Lenovo Legion Toolkit.",
        ),
    ];

    let mut oem_items = Vec::new();
    for (needle, label, cat, guidance) in oem_signatures {
        if let Some(found) = win32_names
            .iter()
            .find(|n| n.to_lowercase().contains(needle))
        {
            oem_items.push(BloatItem {
                id: format!("oem_{}", needle.replace(' ', "_")),
                package_name: found.clone(),
                display_name: found.clone(),
                tier: BloatTier::OemDetected,
                category: cat.to_string(),
                description: format!("Detectado software OEM/terceros: {}", label),
                safety_note: "TunigPulse no borra suites OEM automáticamente para evitar perder control de ventiladores o MUX Switch.".to_string(),
                blocked_reason: None,
                installed: true,
                winget_id: None,
                oem_guidance: Some(guidance.to_string()),
            });
        }
    }

    let cdm = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
    let silent = read_reg_dword(cdm, "SilentInstalledAppsEnabled").unwrap_or(1);
    let oem_pre = read_reg_dword(cdm, "OemPreInstalledAppsEnabled").unwrap_or(1);

    Ok(DebloatScanState {
        safe_items,
        optional_items,
        oem_items,
        anti_reinstall_enabled: silent == 0 && oem_pre == 0,
        has_anti_reinstall_rollback: has_rollback_entry("anti_reinstall_policy"),
        onedrive_folders_redirected: onedrive_redirected,
    })
}

pub fn remove_bloat_packages(ids: Vec<String>) -> Result<DebloatActionResult, String> {
    let mut removed = Vec::new();
    let mut failed = Vec::new();

    for id in ids {
        if id == "onedrive" {
            if are_user_folders_in_onedrive() {
                failed.push("OneDrive (bloqueado por carpetas sincronizadas)".to_string());
                continue;
            }
            let sys32 = Path::new(r"C:\Windows\System32\OneDriveSetup.exe");
            let syswow = Path::new(r"C:\Windows\SysWOW64\OneDriveSetup.exe");
            let setup = if syswow.exists() { syswow } else { sys32 };
            if setup.exists() {
                let _ = run_powershell("Stop-Process -Name 'OneDrive' -Force -ErrorAction SilentlyContinue");
                let out = Command::new(setup)
                    .arg("/uninstall")
                    .creation_flags(CREATE_NO_WINDOW)
                    .output();
                match out {
                    Ok(o) if o.status.success() => removed.push("Microsoft OneDrive".to_string()),
                    _ => failed.push("Microsoft OneDrive".to_string()),
                }
            } else {
                failed.push("OneDriveSetup.exe no encontrado".to_string());
            }
            continue;
        }

        let Some(spec) = CURATED_BLOAT.iter().find(|s| s.id == id) else {
            failed.push(format!("ID no permitido: {}", id));
            continue;
        };

        if is_red_list_package(spec.package_name) {
            failed.push(format!("{} (protegido por Lista Roja)", spec.display_name));
            continue;
        }

        let escaped = spec.package_name.replace('\'', "''");
        let script = format!(
            "$pkgs = @(Get-AppxPackage -Name '{}' -ErrorAction SilentlyContinue); foreach ($p in $pkgs) {{ Remove-AppxPackage -Package $p.PackageFullName -ErrorAction Stop }}; $prov = @(Get-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue | Where-Object {{ $_.DisplayName -eq '{}' }}); foreach ($pr in $prov) {{ Remove-AppxProvisionedPackage -Online -PackageName $pr.PackageName -ErrorAction SilentlyContinue | Out-Null }}",
            escaped, escaped
        );

        match run_powershell_with_timeout(&script, std::time::Duration::from_secs(120)) {
            Ok(_) => {
                let _ = record_rollback_if_absent(RollbackEntry {
                    id: format!("rb_appx_{}", spec.id),
                    tweak_id: format!("appx_{}", spec.id),
                    tweak_name: format!("App removida: {}", spec.display_name),
                    category: "Debloater".to_string(),
                    applied_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                    summary: format!("Paquete: {}", spec.package_name),
                    action: RollbackActionKind::RemovedAppx {
                        package_name: spec.package_name.to_string(),
                        winget_id: spec.winget_id.map(|s| s.to_string()),
                    },
                });
                removed.push(spec.display_name.to_string());
            }
            Err(_) => {
                failed.push(spec.display_name.to_string());
            }
        }
    }

    let message = format!(
        "Debloater finalizado: {} desinstalada(s){}.",
        removed.len(),
        if failed.is_empty() {
            String::new()
        } else {
            format!(", {} omitida(s)/fallida(s)", failed.len())
        }
    );

    Ok(DebloatActionResult {
        removed,
        failed,
        message,
    })
}

pub fn set_anti_reinstall_policy(enable: bool) -> Result<String, String> {
    if !enable && has_rollback_entry("anti_reinstall_policy") {
        return revert_rollback_entry("anti_reinstall_policy");
    }

    let cdm = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
    let copilot = r"Software\Policies\Microsoft\Windows\WindowsCopilot";
    let keys = [
        (cdm, "SilentInstalledAppsEnabled"),
        (cdm, "OemPreInstalledAppsEnabled"),
        (cdm, "PreInstalledAppsEnabled"),
        (cdm, "ContentDeliveryAllowed"),
        (copilot, "TurnOffWindowsCopilot"),
    ];

    if enable {
        let backups = keys
            .iter()
            .map(|(sk, vn)| RegistryBackupItem {
                hive: "HKCU".to_string(),
                subkey: (*sk).to_string(),
                value_name: (*vn).to_string(),
                value_kind: "dword".to_string(),
                previous_dword: read_reg_dword(sk, vn),
                previous_string: None,
            })
            .collect();

        record_rollback_if_absent(RollbackEntry {
            id: "rb_anti_reinstall_policy".to_string(),
            tweak_id: "anti_reinstall_policy".to_string(),
            tweak_name: "Política Anti-Reinstalación & Copilot Off".to_string(),
            category: "Debloater".to_string(),
            applied_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            summary: "Backup de ContentDeliveryManager y WindowsCopilot".to_string(),
            action: RollbackActionKind::RegistryBatch { items: backups },
        })?;
    }

    for (sk, vn) in keys {
        let target = if vn == "TurnOffWindowsCopilot" {
            if enable { 1 } else { 0 }
        } else {
            if enable { 0 } else { 1 }
        };
        write_reg_dword(sk, vn, target)?;
    }

    Ok(if enable {
        "Bloqueo de apps promocionales silenciosas y política Copilot Off activados.".to_string()
    } else {
        "Políticas de apps sugeridas restauradas.".to_string()
    })
}

pub fn parse_winget_upgrade_table(output: &str) -> Vec<WingetUpgradeItem> {
    let lines: Vec<&str> = output.lines().collect();
    let sep_idx = lines.iter().position(|l| {
        let t = l.trim();
        t.len() >= 20 && t.chars().all(|c| c == '-')
    });

    let Some(start) = sep_idx else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for line in &lines[start + 1..] {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Se ")
            || trimmed.starts_with("Los ")
            || trimmed.contains("actualizaciones disponibles")
            || trimmed.contains("upgrades available")
        {
            continue;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() < 5 {
            continue;
        }

        let source = tokens[tokens.len() - 1];
        let available = tokens[tokens.len() - 2];
        let mut ver_idx = tokens.len() - 3;
        let installed = if ver_idx >= 1 && tokens[ver_idx - 1] == "<" {
            ver_idx -= 1;
            format!("< {}", tokens[ver_idx + 1])
        } else {
            tokens[ver_idx].to_string()
        };

        if ver_idx < 2 {
            continue;
        }
        let id = tokens[ver_idx - 1];
        let name = tokens[..ver_idx - 1].join(" ");

        if installed.eq_ignore_ascii_case("Unknown")
            || installed.eq_ignore_ascii_case("Desconocido")
        {
            continue;
        }
        if !id.contains('.') {
            continue;
        }

        items.push(WingetUpgradeItem {
            name,
            id: id.to_string(),
            installed_version: installed,
            available_version: available.to_string(),
            source: source.to_string(),
        });
    }
    items
}

pub fn list_winget_upgrades() -> Result<Vec<WingetUpgradeItem>, String> {
    let out = Command::new("winget")
        .args(["upgrade", "--accept-source-agreements", "--disable-interactivity"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("No se pudo ejecutar winget: {}", e))?;

    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    Ok(parse_winget_upgrade_table(&stdout))
}

pub fn run_winget_upgrade(app_ids: Vec<String>) -> Result<WingetUpgradeResult, String> {
    let mut updated_ids = Vec::new();
    let mut failed_ids = Vec::new();

    for id in app_ids {
        if id.trim().is_empty() || id.contains(' ') {
            failed_ids.push(id);
            continue;
        }
        let out = Command::new("winget")
            .args([
                "upgrade",
                "--id",
                &id,
                "--exact",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--disable-interactivity",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        match out {
            Ok(o) if o.status.success() => updated_ids.push(id),
            _ => failed_ids.push(id),
        }
    }

    let output_summary = format!(
        "{} programa(s) actualizados vía winget{}.",
        updated_ids.len(),
        if failed_ids.is_empty() {
            String::new()
        } else {
            format!(", {} con error o pendientes de cierre de app", failed_ids.len())
        }
    );

    Ok(WingetUpgradeResult {
        updated_ids,
        failed_ids,
        output_summary,
    })
}

pub fn is_allowed_essential_winget_id(id: &str) -> bool {
    CURATED_ESSENTIALS.iter().any(|e| e.winget_id == id)
}

pub fn list_essential_apps() -> Vec<EssentialAppItem> {
    let win32_lower: Vec<String> = installed_win32_display_names()
        .into_iter()
        .map(|s| s.to_lowercase())
        .collect();
    let discord_dir_exists = std::env::var("LOCALAPPDATA")
        .map(|p| Path::new(&p).join("Discord").exists())
        .unwrap_or(false);

    CURATED_ESSENTIALS
        .iter()
        .map(|spec| {
            let mut installed = win32_lower
                .iter()
                .any(|n| n.contains(spec.match_needle));
            if !installed && spec.winget_id == "Discord.Discord" && discord_dir_exists {
                installed = true;
            }
            EssentialAppItem {
                winget_id: spec.winget_id.to_string(),
                name: spec.name.to_string(),
                category: spec.category.to_string(),
                description: spec.description.to_string(),
                installed,
            }
        })
        .collect()
}

pub fn install_essential_apps(winget_ids: Vec<String>) -> Result<EssentialInstallResult, String> {
    let mut installed_ids = Vec::new();
    let mut failed_ids = Vec::new();

    for id in winget_ids {
        if !is_allowed_essential_winget_id(&id) {
            failed_ids.push(id);
            continue;
        }
        let out = Command::new("winget")
            .args([
                "install",
                "--id",
                &id,
                "--exact",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--disable-interactivity",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        match out {
            Ok(o) if o.status.success() => installed_ids.push(id),
            _ => failed_ids.push(id),
        }
    }

    let summary = format!(
        "{} app(s) instalada(s) vía winget{}.",
        installed_ids.len(),
        if failed_ids.is_empty() {
            String::new()
        } else {
            format!(", {} fallida(s) o ya instalada(s)", failed_ids.len())
        }
    );

    Ok(EssentialInstallResult {
        installed_ids,
        failed_ids,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_list_blocks_store_winget_webview2_and_xbox_core() {
        assert!(is_red_list_package("Microsoft.WindowsStore"));
        assert!(is_red_list_package("Microsoft.DesktopAppInstaller"));
        assert!(is_red_list_package("Microsoft.EdgeWebView2Runtime"));
        assert!(is_red_list_package("Microsoft.XboxGamingOverlay"));
        assert!(is_red_list_package("Microsoft.GamingServices"));
        assert!(is_red_list_package("Microsoft.VCLibs.140.00"));
        assert!(!is_red_list_package("Clipchamp.Clipchamp"));
        assert!(!is_red_list_package("Microsoft.BingNews"));
    }

    #[test]
    fn winget_table_parser_extracts_upgrades_from_spanish_output() {
        let sample = r#"
Nombre                           Id                     Versión    Disponible Origen
------------------------------------------------------------------------------------
Discord                          Discord.Discord        1.0.9100   1.0.9200   winget
7-Zip 24.08 (x64)                7zip.7zip              < 24.08    24.09      winget
Algun Programa Raro              Foo.Bar                Desconocido 1.2.0     winget
2 actualizaciones disponibles.
"#;
        let parsed = parse_winget_upgrade_table(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].id, "Discord.Discord");
        assert_eq!(parsed[0].installed_version, "1.0.9100");
        assert_eq!(parsed[1].id, "7zip.7zip");
        assert_eq!(parsed[1].installed_version, "< 24.08");
        assert_eq!(parsed[1].available_version, "24.09");
    }

    #[test]
    fn essential_apps_allowlist_rejects_unknown_ids() {
        assert!(is_allowed_essential_winget_id("Discord.Discord"));
        assert!(is_allowed_essential_winget_id("Microsoft.VCRedist.2015+.x64"));
        assert!(!is_allowed_essential_winget_id("Random.Malware.App"));
        assert!(!is_allowed_essential_winget_id("Discord.Discord && calc.exe"));
    }
}

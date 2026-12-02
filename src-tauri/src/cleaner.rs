use crate::powershell::run_powershell;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};
use sysinfo::{Disks, System};
use walkdir::WalkDir;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CleanTier {
    RoutineSafe,
    MaintenanceAdvanced,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanTarget {
    pub id: String,
    pub name: String,
    pub tier: CleanTier,
    pub category: String,
    pub description: String,
    pub safety_note: String,
    pub warning_note: Option<String>,
    pub blocked_reason: Option<String>,
    pub size_bytes: u64,
    pub size_mb: f64,
    pub file_count: usize,
    pub default_selected: bool,
    pub paths_preview: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamRedistItem {
    pub game_name: String,
    pub folder_path: String,
    pub size_bytes: u64,
    pub size_mb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanScanSummary {
    pub scanned_at: String,
    pub routine_targets: Vec<CleanTarget>,
    pub advanced_targets: Vec<CleanTarget>,
    pub steam_redists: Vec<SteamRedistItem>,
    pub total_routine_mb: f64,
    pub total_advanced_mb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanTargetResult {
    pub id: String,
    pub name: String,
    pub freed_bytes: u64,
    pub freed_mb: f64,
    pub deleted_files: usize,
    pub skipped_locked: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanExecutionResult {
    pub total_freed_bytes: u64,
    pub total_freed_mb: f64,
    pub total_deleted_files: usize,
    pub total_skipped_locked: usize,
    pub results: Vec<CleanTargetResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DismCleanupResult {
    pub success: bool,
    pub summary: String,
    pub freed_estimate_mb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LargeFileEntry {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub size_mb: f64,
    pub extension: String,
    pub modified_at: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LargeFolderEntry {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub size_mb: f64,
    pub file_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceRadarResult {
    pub root_path: String,
    pub scanned_files: usize,
    pub total_scanned_gb: f64,
    pub duration_ms: u64,
    pub top_files: Vec<LargeFileEntry>,
    pub top_folders: Vec<LargeFolderEntry>,
}

fn round_mb(bytes: u64) -> f64 {
    ((bytes as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0
}

pub fn is_reparse_point(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) => (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0,
        Err(_) => false,
    }
}

pub fn is_protected_system_path(path: &Path) -> bool {
    let raw = path.to_string_lossy().replace('/', "\\").to_uppercase();
    let trimmed = raw.trim_end_matches('\\');

    // Never allow deleting a drive root like "C:" or "C:\"
    if trimmed.len() <= 2 && trimmed.ends_with(':') {
        return true;
    }

    let protected_files = [
        "\\PAGEFILE.SYS",
        "\\HIBERFIL.SYS",
        "\\SWAPFILE.SYS",
        "\\BOOTMGR",
        "\\NTUSER.DAT",
    ];
    if protected_files.iter().any(|suffix| trimmed.ends_with(suffix)) {
        return true;
    }

    let without_drive = if trimmed.len() >= 2 && trimmed.as_bytes()[1] == b':' {
        &trimmed[2..]
    } else {
        trimmed
    };

    let protected_prefixes = [
        "\\WINDOWS",
        "\\PROGRAM FILES",
        "\\PROGRAM FILES (X86)",
        "\\PROGRAMDATA\\MICROSOFT",
        "\\$RECYCLE.BIN",
        "\\SYSTEM VOLUME INFORMATION",
        "\\RECOVERY",
    ];

    protected_prefixes.iter().any(|prefix| {
        without_drive == *prefix || without_drive.starts_with(&format!("{}\\", prefix))
    })
}

pub fn select_old_minidumps(dir: &Path, keep_latest: usize) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if is_reparse_point(&p) {
            continue;
        }
        if p.is_file()
            && p.extension()
                .and_then(|e| e.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("dmp"))
                .unwrap_or(false)
        {
            let mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            files.push((mtime, p));
        }
    }
    files.sort_by_key(|a| std::cmp::Reverse(a.0));
    files.into_iter().skip(keep_latest).map(|(_, p)| p).collect()
}

pub fn discord_cache_dirs(roaming_appdata: &Path) -> Vec<PathBuf> {
    let clients = ["discord", "discordptb", "discordcanary"];
    let safe_subdirs = ["Cache\\Cache_Data", "Code Cache", "GPUCache"];
    let mut dirs = Vec::new();
    for client in clients {
        let base = roaming_appdata.join(client);
        for sub in safe_subdirs {
            dirs.push(base.join(sub));
        }
    }
    dirs
}

pub fn parse_steam_library_paths(vdf_content: &str, primary_steam_dir: &Path) -> Vec<PathBuf> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut libs: Vec<PathBuf> = Vec::new();

    let mut add_unique = |p: PathBuf| {
        let key = p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
        if !key.is_empty() && seen.insert(key) {
            libs.push(p);
        }
    };

    add_unique(primary_steam_dir.to_path_buf());

    for line in vdf_content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("\"path\"") {
            let parts: Vec<&str> = rest.split('"').collect();
            if parts.len() >= 2 {
                let raw_path = parts[1].replace("\\\\", "\\");
                if !raw_path.trim().is_empty() {
                    add_unique(PathBuf::from(raw_path));
                }
            }
        }
    }

    libs
}

fn measure_dir(path: &Path) -> (u64, usize) {
    if !path.exists() || is_reparse_point(path) {
        return (0, 0);
    }
    let mut bytes = 0u64;
    let mut count = 0usize;
    for entry in WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !is_reparse_point(e.path()))
        .flatten()
    {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                bytes += meta.len();
                count += 1;
            }
        }
    }
    (bytes, count)
}

fn measure_paths(paths: &[PathBuf]) -> (u64, usize, Vec<String>) {
    let mut total_bytes = 0u64;
    let mut total_files = 0usize;
    let mut previews = Vec::new();
    for p in paths {
        if p.exists() && !is_reparse_point(p) {
            previews.push(p.to_string_lossy().to_string());
            if p.is_file() {
                if let Ok(m) = fs::metadata(p) {
                    total_bytes += m.len();
                    total_files += 1;
                }
            } else {
                let (b, c) = measure_dir(p);
                total_bytes += b;
                total_files += c;
            }
        }
    }
    (total_bytes, total_files, previews)
}

fn clear_directory_contents(dir: &Path) -> (u64, usize, usize) {
    if !dir.exists() || is_reparse_point(dir) {
        return (0, 0, 0);
    }
    let mut freed = 0u64;
    let mut deleted = 0usize;
    let mut skipped = 0usize;

    // Delete files first, bottom-up for subdirectories, leaving root dir intact.
    for entry in WalkDir::new(dir)
        .min_depth(1)
        .contents_first(true)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !is_reparse_point(e.path()))
        .flatten()
    {
        let p = entry.path();
        if entry.file_type().is_file() {
            let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
            match fs::remove_file(p) {
                Ok(_) => {
                    freed += sz;
                    deleted += 1;
                }
                Err(_) => {
                    skipped += 1;
                }
            }
        } else if entry.file_type().is_dir() {
            let _ = fs::remove_dir(p);
        }
    }

    (freed, deleted, skipped)
}

fn is_process_running(exe_lower: &str) -> bool {
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .any(|p| p.name().to_string_lossy().to_lowercase() == exe_lower)
}

fn is_service_running(name: &str) -> bool {
    let script = format!(
        "(Get-Service -Name '{}' -ErrorAction SilentlyContinue).Status -eq 'Running'",
        name
    );
    run_powershell(&script)
        .map(|s| s.eq_ignore_ascii_case("True"))
        .unwrap_or(false)
}

fn query_recycle_bin() -> (u64, usize) {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct RbStats {
        size_bytes: Option<u64>,
        count: Option<usize>,
    }

    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$shell = New-Object -ComObject Shell.Application
$rb = $shell.Namespace(0xA)
$items = @($rb.Items())
$total = [uint64]0
foreach ($it in $items) {
    if ($it.Size -gt 0) { $total += [uint64]$it.Size }
}
[PSCustomObject]@{ sizeBytes = $total; count = $items.Count } | ConvertTo-Json -Compress
"#;

    match run_powershell(script) {
        Ok(raw) => serde_json::from_str::<RbStats>(&raw)
            .map(|r| (r.size_bytes.unwrap_or(0), r.count.unwrap_or(0)))
            .unwrap_or((0, 0)),
        Err(_) => (0, 0),
    }
}

fn collect_old_crash_dump_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let mem_dmp = PathBuf::from(r"C:\Windows\MEMORY.DMP");
    if mem_dmp.exists() {
        if let Ok(meta) = fs::metadata(&mem_dmp) {
            if let Ok(mtime) = meta.modified() {
                let age = SystemTime::now().duration_since(mtime).unwrap_or_default();
                if age > Duration::from_secs(7 * 24 * 3600) {
                    paths.push(mem_dmp);
                }
            }
        }
    }

    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let user_dumps = PathBuf::from(local).join("CrashDumps");
        if user_dumps.exists() {
            paths.push(user_dumps);
        }
    }

    let old_minidumps = select_old_minidumps(Path::new(r"C:\Windows\Minidump"), 5);
    paths.extend(old_minidumps);
    paths
}

fn find_steam_dir() -> Option<PathBuf> {
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam") {
        if let Ok(path_str) = key.get_value::<String, _>("SteamPath") {
            let p = PathBuf::from(path_str.replace('/', "\\"));
            if p.exists() {
                return Some(p);
            }
        }
    }
    let default = PathBuf::from(r"C:\Program Files (x86)\Steam");
    if default.exists() {
        Some(default)
    } else {
        None
    }
}

fn find_steam_redist_items() -> Vec<SteamRedistItem> {
    let Some(steam_dir) = find_steam_dir() else {
        return Vec::new();
    };
    let vdf_path = steam_dir.join("steamapps").join("libraryfolders.vdf");
    let vdf_content = fs::read_to_string(&vdf_path).unwrap_or_default();
    let libraries = parse_steam_library_paths(&vdf_content, &steam_dir);

    let redist_names = ["_CommonRedist", "Redist", "DirectX", "vcredist"];
    let mut items = Vec::new();

    for lib in libraries {
        let common_dir = lib.join("steamapps").join("common");
        if !common_dir.exists() || is_reparse_point(&common_dir) {
            continue;
        }
        let Ok(games) = fs::read_dir(&common_dir) else {
            continue;
        };
        for game_entry in games.flatten() {
            let game_path = game_entry.path();
            if !game_path.is_dir() || is_reparse_point(&game_path) {
                continue;
            }
            let game_name = game_entry.file_name().to_string_lossy().to_string();
            for r_name in redist_names {
                let candidate = game_path.join(r_name);
                if candidate.is_dir() && !is_reparse_point(&candidate) {
                    let (bytes, _) = measure_dir(&candidate);
                    if bytes > 0 {
                        items.push(SteamRedistItem {
                            game_name: game_name.clone(),
                            folder_path: candidate.to_string_lossy().to_string(),
                            size_bytes: bytes,
                            size_mb: round_mb(bytes),
                        });
                    }
                }
            }
        }
    }

    items.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    items
}

fn get_target_paths(target_id: &str) -> Vec<PathBuf> {
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let roaming = std::env::var("APPDATA").unwrap_or_default();
    let temp = std::env::var("TEMP").unwrap_or_default();

    match target_id {
        "user_temp" => {
            if temp.is_empty() {
                vec![]
            } else {
                vec![PathBuf::from(temp)]
            }
        }
        "windows_temp" => vec![PathBuf::from(r"C:\Windows\Temp")],
        "windows_update_cache" => vec![PathBuf::from(r"C:\Windows\SoftwareDistribution\Download")],
        "discord_cache" => {
            if roaming.is_empty() {
                vec![]
            } else {
                discord_cache_dirs(Path::new(&roaming))
            }
        }
        "spotify_steam_cache" => {
            if local.is_empty() {
                vec![]
            } else {
                let l = Path::new(&local);
                vec![
                    l.join("Spotify\\Data"),
                    l.join("Spotify\\Storage"),
                    l.join("Steam\\htmlcache\\Cache"),
                    l.join("Steam\\htmlcache\\Code Cache"),
                ]
            }
        }
        "browser_caches" => {
            if local.is_empty() {
                vec![]
            } else {
                let l = Path::new(&local);
                let mut paths = vec![
                    l.join("Google\\Chrome\\User Data\\Default\\Cache\\Cache_Data"),
                    l.join("Google\\Chrome\\User Data\\Default\\Code Cache"),
                    l.join("Microsoft\\Edge\\User Data\\Default\\Cache\\Cache_Data"),
                    l.join("Microsoft\\Edge\\User Data\\Default\\Code Cache"),
                    l.join("BraveSoftware\\Brave-Browser\\User Data\\Default\\Cache\\Cache_Data"),
                    l.join("BraveSoftware\\Brave-Browser\\User Data\\Default\\Code Cache"),
                ];
                if !roaming.is_empty() {
                    let r = Path::new(&roaming);
                    paths.push(r.join("Opera Software\\Opera GX Stable\\Cache\\Cache_Data"));
                }
                paths
            }
        }
        "crash_dumps_old" => collect_old_crash_dump_paths(),
        "gpu_shader_cache" => {
            let mut paths = Vec::new();
            if !local.is_empty() {
                let l = Path::new(&local);
                paths.extend([
                    l.join("D3DSCache"),
                    l.join("NVIDIA\\DXCache"),
                    l.join("NVIDIA\\GLCache"),
                    l.join("AMD\\DxCache"),
                    l.join("AMD\\GLCache"),
                    l.join("AMD\\VkCache"),
                ]);
            }
            if !roaming.is_empty() {
                paths.push(Path::new(&roaming).join("NVIDIA\\ComputeCache"));
            }
            paths
        }
        _ => Vec::new(),
    }
}

pub fn scan_cleaner_targets() -> CleanScanSummary {
    let trusted_installer_active = is_service_running("TrustedInstaller");
    let discord_running = is_process_running("discord.exe");

    let mut routine_targets = Vec::new();

    // 1. User Temp
    {
        let paths = get_target_paths("user_temp");
        let (bytes, count, previews) = measure_paths(&paths);
        routine_targets.push(CleanTarget {
            id: "user_temp".to_string(),
            name: "Temporales del Usuario (%TEMP%)".to_string(),
            tier: CleanTier::RoutineSafe,
            category: "Sistema".to_string(),
            description: "Archivos temporales dejados por instaladores y apps de tu usuario.".to_string(),
            safety_note: "Omite archivos bloqueados actualmente en uso sin errores.".to_string(),
            warning_note: None,
            blocked_reason: None,
            size_bytes: bytes,
            size_mb: round_mb(bytes),
            file_count: count,
            default_selected: true,
            paths_preview: previews,
        });
    }

    // 2. Windows Temp
    {
        let paths = get_target_paths("windows_temp");
        let (bytes, count, previews) = measure_paths(&paths);
        routine_targets.push(CleanTarget {
            id: "windows_temp".to_string(),
            name: "Temporales de Windows (C:\\Windows\\Temp)".to_string(),
            tier: CleanTier::RoutineSafe,
            category: "Sistema".to_string(),
            description: "Residuos temporales del sistema y servicios.".to_string(),
            safety_note: "No toca Prefetch ni archivos críticos del sistema.".to_string(),
            warning_note: None,
            blocked_reason: None,
            size_bytes: bytes,
            size_mb: round_mb(bytes),
            file_count: count,
            default_selected: true,
            paths_preview: previews,
        });
    }

    // 3. Windows Update Cache
    {
        let paths = get_target_paths("windows_update_cache");
        let (bytes, count, previews) = measure_paths(&paths);
        routine_targets.push(CleanTarget {
            id: "windows_update_cache".to_string(),
            name: "Caché de descargas de Windows Update".to_string(),
            tier: CleanTier::RoutineSafe,
            category: "Windows Update".to_string(),
            description: "Instaladores ya descargados en SoftwareDistribution\\Download.".to_string(),
            safety_note: "Verifica que TrustedInstaller no esté instalando parches.".to_string(),
            warning_note: None,
            blocked_reason: if trusted_installer_active {
                Some("TrustedInstaller está activo instalando actualizaciones. Esperá a que termine.".to_string())
            } else {
                None
            },
            size_bytes: bytes,
            size_mb: round_mb(bytes),
            file_count: count,
            default_selected: !trusted_installer_active,
            paths_preview: previews,
        });
    }

    // 4. Discord Cache (Anti-logout)
    {
        let paths = get_target_paths("discord_cache");
        let (bytes, count, previews) = measure_paths(&paths);
        routine_targets.push(CleanTarget {
            id: "discord_cache".to_string(),
            name: "Caché multimedia de Discord".to_string(),
            tier: CleanTier::RoutineSafe,
            category: "Apps".to_string(),
            description: "Imágenes, GIFs y videos cacheados en Cache_Data / Code Cache / GPUCache.".to_string(),
            safety_note: "Anti-Logout: conserva Local Storage y tokens de sesión.".to_string(),
            warning_note: if discord_running {
                Some("Discord está abierto: algunos archivos en uso se omitirán hasta cerrarlo.".to_string())
            } else {
                None
            },
            blocked_reason: None,
            size_bytes: bytes,
            size_mb: round_mb(bytes),
            file_count: count,
            default_selected: true,
            paths_preview: previews,
        });
    }

    // 5. Spotify & Steam Cache
    {
        let paths = get_target_paths("spotify_steam_cache");
        let (bytes, count, previews) = measure_paths(&paths);
        routine_targets.push(CleanTarget {
            id: "spotify_steam_cache".to_string(),
            name: "Caché de Spotify & Navegador Steam".to_string(),
            tier: CleanTier::RoutineSafe,
            category: "Apps".to_string(),
            description: "Caché web de tienda Steam y caché temporal de carátulas/audio en Spotify.".to_string(),
            safety_note: "No borra descargas offline, juegos ni credenciales.".to_string(),
            warning_note: None,
            blocked_reason: None,
            size_bytes: bytes,
            size_mb: round_mb(bytes),
            file_count: count,
            default_selected: true,
            paths_preview: previews,
        });
    }

    // 6. Browser Caches (Optional)
    {
        let paths = get_target_paths("browser_caches");
        let (bytes, count, previews) = measure_paths(&paths);
        routine_targets.push(CleanTarget {
            id: "browser_caches".to_string(),
            name: "Caché de Navegadores (Chrome / Edge / Brave / Opera GX)".to_string(),
            tier: CleanTier::RoutineSafe,
            category: "Navegadores".to_string(),
            description: "Solo archivos temporales Cache_Data y Code Cache.".to_string(),
            safety_note: "Conserva contraseñas, cookies, sesiones abiertas y marcadores.".to_string(),
            warning_note: None,
            blocked_reason: None,
            size_bytes: bytes,
            size_mb: round_mb(bytes),
            file_count: count,
            default_selected: false,
            paths_preview: previews,
        });
    }

    // 7. Old Crash Dumps (preserves latest 5 minidumps)
    {
        let paths = get_target_paths("crash_dumps_old");
        let (bytes, count, previews) = measure_paths(&paths);
        routine_targets.push(CleanTarget {
            id: "crash_dumps_old".to_string(),
            name: "Volcados antiguos (MEMORY.DMP > 7d y CrashDumps)".to_string(),
            tier: CleanTier::RoutineSafe,
            category: "Diagnóstico".to_string(),
            description: "Limpia volcados pesados viejos y CrashDumps locales.".to_string(),
            safety_note: "Preserva siempre los últimos 5 Minidumps para diagnóstico BSOD.".to_string(),
            warning_note: None,
            blocked_reason: None,
            size_bytes: bytes,
            size_mb: round_mb(bytes),
            file_count: count,
            default_selected: true,
            paths_preview: previews,
        });
    }

    // 8. Recycle Bin
    {
        let (rb_bytes, rb_count) = query_recycle_bin();
        routine_targets.push(CleanTarget {
            id: "recycle_bin".to_string(),
            name: "Papelera de Reciclaje".to_string(),
            tier: CleanTier::RoutineSafe,
            category: "Sistema".to_string(),
            description: "Vacía los archivos actualmente enviados a la Papelera.".to_string(),
            safety_note: "Opcional (desmarcado por defecto para evitar borrar algo que quieras recuperar).".to_string(),
            warning_note: None,
            blocked_reason: None,
            size_bytes: rb_bytes,
            size_mb: round_mb(rb_bytes),
            file_count: rb_count,
            default_selected: false,
            paths_preview: vec!["Shell.RecycleBin".to_string()],
        });
    }

    // Tier 2: Advanced Maintenance
    let mut advanced_targets = Vec::new();

    // Shader Cache Reset
    {
        let paths = get_target_paths("gpu_shader_cache");
        let (bytes, count, previews) = measure_paths(&paths);
        advanced_targets.push(CleanTarget {
            id: "gpu_shader_cache".to_string(),
            name: "Resetear Caché de Shaders GPU (DirectX / NVIDIA / AMD)".to_string(),
            tier: CleanTier::MaintenanceAdvanced,
            category: "Mantenimiento GPU".to_string(),
            description: "Elimina shaders compilados en D3DSCache, DXCache, GLCache y AMD DxCache.".to_string(),
            safety_note: "Útil tras cambiar de GPU, actualizar drivers o sufrir stuttering anormal.".to_string(),
            warning_note: Some("La primera partida después de limpiar puede tener tirones leves mientras los juegos recompilan shaders.".to_string()),
            blocked_reason: None,
            size_bytes: bytes,
            size_mb: round_mb(bytes),
            file_count: count,
            default_selected: false,
            paths_preview: previews,
        });
    }

    // Steam _CommonRedist
    let steam_redists = find_steam_redist_items();
    {
        let total_redist_bytes: u64 = steam_redists.iter().map(|i| i.size_bytes).sum();
        let previews: Vec<String> = steam_redists.iter().take(8).map(|i| i.folder_path.clone()).collect();
        advanced_targets.push(CleanTarget {
            id: "steam_common_redist".to_string(),
            name: "Instaladores repetidos de Steam (_CommonRedist / DirectX)".to_string(),
            tier: CleanTier::MaintenanceAdvanced,
            category: "Juegos".to_string(),
            description: "Carpetas de DirectX/Visual C++ ya instaladas que quedan duplicadas dentro de cada juego.".to_string(),
            safety_note: "En juegos muy antiguos ocasionalmente Steam re-verifica 1 archivo al abrir.".to_string(),
            warning_note: None,
            blocked_reason: None,
            size_bytes: total_redist_bytes,
            size_mb: round_mb(total_redist_bytes),
            file_count: steam_redists.len(),
            default_selected: false,
            paths_preview: previews,
        });
    }

    let total_routine_bytes: u64 = routine_targets.iter().map(|t| t.size_bytes).sum();
    let total_advanced_bytes: u64 = advanced_targets.iter().map(|t| t.size_bytes).sum();

    CleanScanSummary {
        scanned_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        routine_targets,
        advanced_targets,
        steam_redists,
        total_routine_mb: round_mb(total_routine_bytes),
        total_advanced_mb: round_mb(total_advanced_bytes),
    }
}

pub fn execute_cleanup(target_ids: Vec<String>) -> CleanExecutionResult {
    let mut results = Vec::new();
    let mut total_freed_bytes = 0u64;
    let mut total_deleted_files = 0usize;
    let mut total_skipped_locked = 0usize;

    for id in target_ids {
        let res = match id.as_str() {
            "windows_update_cache" => {
                if is_service_running("TrustedInstaller") {
                    CleanTargetResult {
                        id: id.clone(),
                        name: "Caché de Windows Update".to_string(),
                        freed_bytes: 0,
                        freed_mb: 0.0,
                        deleted_files: 0,
                        skipped_locked: 0,
                        error: Some("TrustedInstaller activo; limpieza omitida por seguridad.".to_string()),
                    }
                } else {
                    let was_wuauserv = is_service_running("wuauserv");
                    if was_wuauserv {
                        let _ = run_powershell("Stop-Service -Name wuauserv -Force -ErrorAction SilentlyContinue");
                    }
                    let (freed, deleted, skipped) =
                        clear_directory_contents(Path::new(r"C:\Windows\SoftwareDistribution\Download"));
                    if was_wuauserv {
                        let _ = run_powershell("Start-Service -Name wuauserv -ErrorAction SilentlyContinue");
                    }
                    CleanTargetResult {
                        id: id.clone(),
                        name: "Caché de Windows Update".to_string(),
                        freed_bytes: freed,
                        freed_mb: round_mb(freed),
                        deleted_files: deleted,
                        skipped_locked: skipped,
                        error: None,
                    }
                }
            }
            "recycle_bin" => {
                let (before_bytes, before_count) = query_recycle_bin();
                let cmd_res = run_powershell("Clear-RecycleBin -Force -ErrorAction SilentlyContinue");
                let (after_bytes, _) = query_recycle_bin();
                let freed = before_bytes.saturating_sub(after_bytes);
                CleanTargetResult {
                    id: id.clone(),
                    name: "Papelera de Reciclaje".to_string(),
                    freed_bytes: freed,
                    freed_mb: round_mb(freed),
                    deleted_files: if cmd_res.is_ok() { before_count } else { 0 },
                    skipped_locked: 0,
                    error: cmd_res.err(),
                }
            }
            "crash_dumps_old" => {
                let paths = collect_old_crash_dump_paths();
                let mut freed = 0u64;
                let mut deleted = 0usize;
                let mut skipped = 0usize;
                for p in paths {
                    if p.is_file() && !is_reparse_point(&p) {
                        let sz = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                        match fs::remove_file(&p) {
                            Ok(_) => {
                                freed += sz;
                                deleted += 1;
                            }
                            Err(_) => skipped += 1,
                        }
                    } else if p.is_dir() {
                        let (f, d, s) = clear_directory_contents(&p);
                        freed += f;
                        deleted += d;
                        skipped += s;
                    }
                }
                CleanTargetResult {
                    id: id.clone(),
                    name: "Volcados antiguos".to_string(),
                    freed_bytes: freed,
                    freed_mb: round_mb(freed),
                    deleted_files: deleted,
                    skipped_locked: skipped,
                    error: None,
                }
            }
            "steam_common_redist" => {
                let items = find_steam_redist_items();
                let mut freed = 0u64;
                let mut deleted = 0usize;
                let mut skipped = 0usize;
                for item in items {
                    let p = PathBuf::from(&item.folder_path);
                    if p.is_dir() && !is_reparse_point(&p) && !is_protected_system_path(&p) {
                        let (f, d, s) = clear_directory_contents(&p);
                        let _ = fs::remove_dir(&p);
                        freed += f;
                        deleted += d;
                        skipped += s;
                    }
                }
                CleanTargetResult {
                    id: id.clone(),
                    name: "Redistribuibles de Steam".to_string(),
                    freed_bytes: freed,
                    freed_mb: round_mb(freed),
                    deleted_files: deleted,
                    skipped_locked: skipped,
                    error: None,
                }
            }
            "user_temp"
            | "windows_temp"
            | "discord_cache"
            | "spotify_steam_cache"
            | "browser_caches"
            | "gpu_shader_cache" => {
                let display = match id.as_str() {
                    "user_temp" => "Temporales del Usuario (%TEMP%)",
                    "windows_temp" => "Temporales de Windows",
                    "discord_cache" => "Caché multimedia de Discord",
                    "spotify_steam_cache" => "Caché de Spotify & Steam",
                    "browser_caches" => "Caché de Navegadores",
                    "gpu_shader_cache" => "Caché de Shaders GPU",
                    other => other,
                };
                let paths = get_target_paths(&id);
                let mut freed = 0u64;
                let mut deleted = 0usize;
                let mut skipped = 0usize;
                for p in paths {
                    let (f, d, s) = clear_directory_contents(&p);
                    freed += f;
                    deleted += d;
                    skipped += s;
                }
                CleanTargetResult {
                    id: id.clone(),
                    name: display.to_string(),
                    freed_bytes: freed,
                    freed_mb: round_mb(freed),
                    deleted_files: deleted,
                    skipped_locked: skipped,
                    error: None,
                }
            }
            _ => CleanTargetResult {
                id: id.clone(),
                name: id.clone(),
                freed_bytes: 0,
                freed_mb: 0.0,
                deleted_files: 0,
                skipped_locked: 0,
                error: Some("Objetivo no permitido o desconocido.".to_string()),
            },
        };

        total_freed_bytes += res.freed_bytes;
        total_deleted_files += res.deleted_files;
        total_skipped_locked += res.skipped_locked;
        results.push(res);
    }

    CleanExecutionResult {
        total_freed_bytes,
        total_freed_mb: round_mb(total_freed_bytes),
        total_deleted_files,
        total_skipped_locked,
        results,
    }
}

fn c_drive_free_bytes() -> u64 {
    let disks = Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .find(|d| d.mount_point().to_string_lossy().to_uppercase().starts_with("C:"))
        .map(|d| d.available_space())
        .unwrap_or(0)
}

pub fn run_dism_component_cleanup() -> Result<DismCleanupResult, String> {
    if !crate::maintenance::is_running_as_admin() {
        return Err("La limpieza de componentes WinSxS (DISM) requiere ejecutar TunigPulse como Administrador.".to_string());
    }

    let before = c_drive_free_bytes();

    let output = Command::new("DISM.exe")
        .args(["/Online", "/Cleanup-Image", "/StartComponentCleanup"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("No se pudo ejecutar DISM.exe: {}", e))?;

    let after = c_drive_free_bytes();
    let freed = after.saturating_sub(before);
    let stdout = crate::maintenance::decode_windows_console_output(&output.stdout)
        .trim()
        .to_string();
    let stderr = crate::maintenance::decode_windows_console_output(&output.stderr)
        .trim()
        .to_string();

    let summary = if output.status.success() {
        if stdout.is_empty() {
            "DISM StartComponentCleanup completado correctamente.".to_string()
        } else {
            stdout.lines().last().unwrap_or("Completado.").to_string()
        }
    } else {
        format!("DISM finalizó con código {:?}: {} {}", output.status.code(), stdout, stderr)
    };

    Ok(DismCleanupResult {
        success: output.status.success(),
        summary,
        freed_estimate_mb: round_mb(freed),
    })
}

fn classify_file_ext(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "ts" => "Video",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" => "Comprimido",
        "iso" | "img" | "exe" | "msi" | "msix" => "Instalador / ISO",
        "pak" | "vpk" | "bin" | "wad" | "cas" | "uasset" => "Juego / Asset",
        "pdf" | "docx" | "xlsx" | "pptx" | "psd" => "Documento / Media",
        _ => "Archivo",
    }
}

pub fn scan_space_radar(root_path: String, min_size_mb: u64) -> Result<SpaceRadarResult, String> {
    let root = PathBuf::from(&root_path);
    if !root.exists() || !root.is_dir() {
        return Err(format!("La ruta '{}' no existe o no es una carpeta.", root_path));
    }

    let started = Instant::now();
    let min_bytes = min_size_mb.max(1) * 1024 * 1024;
    let is_drive_root = root_path.trim_end_matches('\\').len() <= 2;

    let mut scanned_files = 0usize;
    let mut total_scanned_bytes = 0u64;
    let mut large_files: Vec<LargeFileEntry> = Vec::new();
    let mut folder_stats: HashMap<PathBuf, (u64, usize)> = HashMap::new();

    for entry in WalkDir::new(&root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            let p = e.path();
            if is_reparse_point(p) {
                return false;
            }
            if is_drive_root && e.depth() >= 1 && e.file_type().is_dir() {
                let name_upper = e.file_name().to_string_lossy().to_uppercase();
                if matches!(
                    name_upper.as_str(),
                    "WINDOWS" | "$RECYCLE.BIN" | "SYSTEM VOLUME INFORMATION" | "RECOVERY"
                ) {
                    return false;
                }
            }
            true
        })
        .flatten()
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let sz = meta.len();
        scanned_files += 1;
        total_scanned_bytes += sz;

        let file_path = entry.path();
        if let Ok(rel) = file_path.strip_prefix(&root) {
            let comps: Vec<_> = rel.components().collect();
            if comps.len() >= 2 {
                // Aggregate by depth-1 (or depth-2 for Users\<name>\...)
                let bucket_depth = if comps[0].as_os_str().to_string_lossy().eq_ignore_ascii_case("Users")
                    && comps.len() >= 3
                {
                    2
                } else {
                    1
                };
                let mut folder_key = root.clone();
                for c in comps.iter().take(bucket_depth) {
                    folder_key.push(c.as_os_str());
                }
                let entry_stat = folder_stats.entry(folder_key).or_insert((0, 0));
                entry_stat.0 += sz;
                entry_stat.1 += 1;
            }
        }

        if sz >= min_bytes {
            let ext = file_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_string();
            let modified_at = meta
                .modified()
                .ok()
                .map(|t| {
                    let dt: DateTime<Local> = t.into();
                    dt.format("%Y-%m-%d").to_string()
                })
                .unwrap_or_else(|| "N/D".to_string());

            large_files.push(LargeFileEntry {
                name: entry.file_name().to_string_lossy().to_string(),
                path: file_path.to_string_lossy().to_string(),
                size_bytes: sz,
                size_mb: round_mb(sz),
                category: classify_file_ext(&ext).to_string(),
                extension: ext,
                modified_at,
            });
        }
    }

    large_files.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    large_files.truncate(30);

    let mut top_folders: Vec<LargeFolderEntry> = folder_stats
        .into_iter()
        .map(|(p, (bytes, count))| LargeFolderEntry {
            name: p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| p.to_string_lossy().to_string()),
            path: p.to_string_lossy().to_string(),
            size_bytes: bytes,
            size_mb: round_mb(bytes),
            file_count: count,
        })
        .collect();
    top_folders.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    top_folders.truncate(15);

    Ok(SpaceRadarResult {
        root_path,
        scanned_files,
        total_scanned_gb: ((total_scanned_bytes as f64 / 1_000_000_000.0) * 100.0).round() / 100.0,
        duration_ms: started.elapsed().as_millis() as u64,
        top_files: large_files,
        top_folders,
    })
}

pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.exists() {
        return Err("La ruta ya no existe.".to_string());
    }
    Command::new("explorer.exe")
        .arg(format!("/select,{}", path))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("No se pudo abrir el Explorador: {}", e))?;
    Ok(())
}

pub fn move_file_to_recycle_bin(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if is_protected_system_path(p) {
        return Err("Archivo protegido del sistema: operación bloqueada por seguridad.".to_string());
    }
    if !p.exists() || !p.is_file() {
        return Err("El archivo no existe o no es un archivo válido.".to_string());
    }
    if is_reparse_point(p) {
        return Err("No se permite enviar enlaces simbólicos desde el Radar.".to_string());
    }

    let escaped = path.replace('\'', "''");
    let script = format!(
        "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile('{}', 'OnlyErrorDialogs', 'SendToRecycleBin')",
        escaped
    );
    run_powershell(&script)?;
    if p.exists() {
        return Err("El archivo no pudo moverse a la Papelera (puede estar en uso).".to_string());
    }
    Ok(())
}

pub fn get_quick_radar_paths() -> Vec<(String, String)> {
    let mut items = Vec::new();
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let dl = Path::new(&profile).join("Downloads");
        if dl.exists() {
            items.push(("Descargas".to_string(), dl.to_string_lossy().to_string()));
        }
        items.push(("Mi Usuario".to_string(), profile));
    }
    let disks = Disks::new_with_refreshed_list();
    let mut seen_mounts = HashSet::new();
    for d in disks.list() {
        let mp = d.mount_point().to_string_lossy().to_string();
        if seen_mounts.insert(mp.clone()) {
            let label = format!("Disco {}", mp.trim_end_matches('\\'));
            items.push((label, mp));
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::io::Write;
    use std::thread::sleep;

    #[test]
    fn protected_path_guard_blocks_windows_and_pagefile() {
        assert!(is_protected_system_path(Path::new(r"C:\Windows\System32\ntoskrnl.exe")));
        assert!(is_protected_system_path(Path::new(r"C:\Program Files\App\bin.exe")));
        assert!(is_protected_system_path(Path::new(r"C:\pagefile.sys")));
        assert!(is_protected_system_path(Path::new(r"C:\hiberfil.sys")));
        assert!(is_protected_system_path(Path::new(r"C:\")));
        assert!(!is_protected_system_path(Path::new(r"C:\Users\Demo\Downloads\ubuntu.iso")));
    }

    #[test]
    fn steam_vdf_parser_extracts_libraries() {
        let sample = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
	}
}
"#;
        let libs = parse_steam_library_paths(sample, Path::new(r"C:\Program Files (x86)\Steam"));
        assert_eq!(libs.len(), 2);
        assert_eq!(libs[1], PathBuf::from(r"D:\SteamLibrary"));
    }

    #[test]
    fn discord_cache_paths_never_include_tokens() {
        let dirs = discord_cache_dirs(Path::new(r"C:\Users\Test\AppData\Roaming"));
        assert!(!dirs.is_empty());
        for d in dirs {
            let s = d.to_string_lossy().to_lowercase();
            assert!(!s.contains("local storage"));
            assert!(!s.contains("session storage"));
            assert!(!s.contains("local state"));
        }
    }

    #[test]
    fn minidump_policy_keeps_latest_five() {
        let temp_dir = std::env::temp_dir().join(format!("tunigpulse_minidump_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        for i in 1..=7 {
            let p = temp_dir.join(format!("dump_{}.dmp", i));
            let mut f = File::create(&p).unwrap();
            writeln!(f, "dump {}", i).unwrap();
            sleep(Duration::from_millis(25));
        }

        let to_delete = select_old_minidumps(&temp_dir, 5);
        assert_eq!(to_delete.len(), 2);
        let names: Vec<String> = to_delete
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
            .collect();
        assert!(names.contains(&"dump_1.dmp".to_string()));
        assert!(names.contains(&"dump_2.dmp".to_string()));
        assert!(!names.contains(&"dump_7.dmp".to_string()));

        let _ = fs::remove_dir_all(&temp_dir);
    }
}

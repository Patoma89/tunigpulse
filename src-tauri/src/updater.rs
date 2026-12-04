use crate::powershell::{run_powershell, run_powershell_with_timeout};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const PAGES_LATEST_JSON: &str = "https://patoma89.github.io/tunigpulse/latest.json";
const WEB_LATEST_RELEASE: &str = "https://github.com/Patoma89/tunigpulse/releases/latest";
const GITHUB_API_LATEST: &str = "https://api.github.com/repos/Patoma89/tunigpulse/releases/latest";
const ALLOWED_DOWNLOAD_PREFIX: &str = "https://github.com/Patoma89/tunigpulse/releases/download/";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub installer_url: Option<String>,
    pub expected_sha256: Option<String>,
    pub release_notes: String,
    pub published_at: String,
}

fn find_sha256_token(text: &str) -> Option<String> {
    for token in text.split(|c: char| !c.is_ascii_hexdigit()) {
        if token.len() == 64 {
            return Some(token.to_ascii_lowercase());
        }
    }
    None
}

pub fn extract_sha256_for_asset(release_notes: &str, installer_url: Option<&str>) -> Option<String> {
    let asset_name = installer_url
        .and_then(|u| u.rsplit('/').next())
        .map(|s| s.to_lowercase());

    // Prefer lines mentioning the exact setup asset or "setup.exe"
    for line in release_notes.lines() {
        let lower = line.to_lowercase();
        let matches_asset = asset_name
            .as_deref()
            .map(|name| lower.contains(name))
            .unwrap_or(false)
            || lower.contains("setup.exe");
        if matches_asset {
            if let Some(hash) = find_sha256_token(line) {
                return Some(hash);
            }
        }
    }

    // Fallback: if there is a single standalone 64-hex token in the notes
    let all_hashes: Vec<String> = release_notes
        .split(|c: char| !c.is_ascii_hexdigit())
        .filter(|t| t.len() == 64)
        .map(|t| t.to_ascii_lowercase())
        .collect();
    if all_hashes.len() == 1 {
        return all_hashes.into_iter().next();
    }
    None
}

pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|e| format!("No se pudo abrir archivo para SHA-256: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Error leyendo archivo para SHA-256: {}", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{:02x}", b)).collect())
}

pub fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches('v').trim_start_matches('V');
    let clean_core = clean.split('-').next().unwrap_or(clean);
    let mut parts = clean_core.split('.');
    let major = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    (major, minor, patch)
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

pub fn is_valid_update_download_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.starts_with(ALLOWED_DOWNLOAD_PREFIX) && trimmed.to_lowercase().ends_with(".exe")
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsReleasePayload {
    tag_name: Option<String>,
    html_url: Option<String>,
    body: Option<String>,
    published_at: Option<String>,
    installer_url: Option<String>,
    expected_sha256: Option<String>,
}

pub fn check_app_update() -> Result<AppUpdateInfo, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$headers = @{{ 'User-Agent' = 'TunigPulse-Updater' }}

# 1. Primary: GitHub Pages static latest.json (zero API rate limit)
try {{
    $manifest = Invoke-RestMethod -Uri '{}' -Headers $headers -TimeoutSec 8
    if ($manifest -and $manifest.version -and $manifest.installerUrl) {{
        [PSCustomObject]@{{
            tagName = "v$($manifest.version)".TrimStart('v')
            htmlUrl = "$($manifest.releaseUrl)"
            body = "$($manifest.releaseNotes)"
            publishedAt = "$($manifest.publishedAt)"
            installerUrl = "$($manifest.installerUrl)"
            expectedSha256 = if ($manifest.expectedSha256) {{ "$($manifest.expectedSha256)" }} else {{ $null }}
        }} | ConvertTo-Json -Depth 4 -Compress
        exit 0
    }}
}} catch {{}}

# 2. Fallback: GitHub web /releases/latest redirect (zero API rate limit)
try {{
    $resp = Invoke-WebRequest -Uri '{}' -UseBasicParsing -MaximumRedirection 5 -TimeoutSec 8
    $finalUri = "$($resp.BaseResponse.ResponseUri.AbsoluteUri)"
    if (-not $finalUri -and $resp.Headers.Location) {{ $finalUri = "$($resp.Headers.Location)" }}
    if ($finalUri -match '/releases/tag/v?([0-9]+\.[0-9]+\.[0-9]+)') {{
        $ver = $Matches[1]
        [PSCustomObject]@{{
            tagName = "v$ver"
            htmlUrl = "https://github.com/Patoma89/tunigpulse/releases/tag/v$ver"
            body = ""
            publishedAt = ""
            installerUrl = "https://github.com/Patoma89/tunigpulse/releases/download/v$ver/TunigPulse_${{ver}}_x64-setup.exe"
            expectedSha256 = $null
        }} | ConvertTo-Json -Depth 4 -Compress
        exit 0
    }}
}} catch {{}}

# 3. Last resort: GitHub REST API
$rel = Invoke-RestMethod -Uri '{}' -Headers $headers -TimeoutSec 10
$setupAsset = $rel.assets | Where-Object {{ $_.name -like '*setup.exe' }} | Select-Object -First 1
if (-not $setupAsset) {{
    $setupAsset = $rel.assets | Where-Object {{ $_.name -like '*.exe' }} | Select-Object -First 1
}}
[PSCustomObject]@{{
    tagName = "$($rel.tag_name)"
    htmlUrl = "$($rel.html_url)"
    body = "$($rel.body)"
    publishedAt = "$($rel.published_at)"
    installerUrl = if ($setupAsset) {{ "$($setupAsset.browser_download_url)" }} else {{ $null }}
    expectedSha256 = $null
}} | ConvertTo-Json -Depth 4 -Compress
"#,
        PAGES_LATEST_JSON, WEB_LATEST_RELEASE, GITHUB_API_LATEST
    );

    let raw = run_powershell(&script).map_err(|err| {
        if err.to_lowercase().contains("rate limit") {
            "GitHub alcanzó el límite temporal de consultas para tu IP. Intentá de nuevo en unos minutos o abrí la página oficial para descargar.".to_string()
        } else {
            "No se pudo conectar con GitHub para buscar actualizaciones. Verificá tu conexión a Internet.".to_string()
        }
    })?;
    let payload: PsReleasePayload = serde_json::from_str(&raw)
        .map_err(|e| format!("Error leyendo respuesta de actualización: {}", e))?;

    let latest_tag = payload
        .tag_name
        .unwrap_or_else(|| current_version.clone());
    let latest_clean = latest_tag.trim_start_matches('v').trim_start_matches('V').to_string();
    let update_available = is_newer_version(&current_version, &latest_clean);
    let published = payload
        .published_at
        .unwrap_or_default()
        .chars()
        .take(10)
        .collect::<String>();

    let notes = payload.body.unwrap_or_default();
    let expected_sha256 = payload
        .expected_sha256
        .filter(|s| s.trim().len() == 64)
        .or_else(|| extract_sha256_for_asset(&notes, payload.installer_url.as_deref()));

    Ok(AppUpdateInfo {
        current_version,
        latest_version: latest_clean,
        update_available,
        release_url: payload
            .html_url
            .unwrap_or_else(|| "https://github.com/Patoma89/tunigpulse/releases".to_string()),
        installer_url: payload.installer_url,
        expected_sha256,
        release_notes: notes,
        published_at: published,
    })
}

pub fn download_and_launch_update(
    download_url: &str,
    expected_sha256: Option<&str>,
) -> Result<String, String> {
    if !is_valid_update_download_url(download_url) {
        return Err("URL de actualización bloqueada: solo se permiten instaladores oficiales de Patoma89/tunigpulse.".to_string());
    }

    let dest = std::env::temp_dir().join("TunigPulse-Setup-Update.exe");
    let dest_str = dest.to_string_lossy().to_string();
    let escaped_url = download_url.replace('\'', "''");
    let escaped_dest = dest_str.replace('\'', "''");
    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing -TimeoutSec 90
Write-Output '{}'
"#,
        escaped_url, escaped_dest, escaped_dest
    );

    run_powershell_with_timeout(&script, Duration::from_secs(120))?;

    let actual_sha = compute_file_sha256(&dest)?;
    let verified = if let Some(exp) = expected_sha256.map(|s| s.trim()).filter(|s| s.len() == 64) {
        if !actual_sha.eq_ignore_ascii_case(exp) {
            let _ = fs::remove_file(&dest);
            return Err(format!(
                "Verificación SHA-256 fallida: esperado {}..., obtenido {}.... Archivo eliminado por seguridad.",
                &exp[..12],
                &actual_sha[..12]
            ));
        }
        true
    } else {
        false
    };

    Command::new(&dest)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Descargado, pero no se pudo iniciar el instalador: {}", e))?;

    if verified {
        Ok(format!(
            "Instalador verificado con SHA-256 ({}...) e iniciado. Cerrando TunigPulse para completar actualización.",
            &actual_sha[..12]
        ))
    } else {
        Ok(format!(
            "Instalador descargado (SHA-256: {}...) e iniciado. Cerrando TunigPulse para completar actualización.",
            &actual_sha[..12]
        ))
    }
}

pub fn is_allowed_external_url(url: &str) -> bool {
    let trimmed = url.trim();
    const ALLOWED_PREFIXES: &[&str] = &[
        "https://github.com/Patoma89/tunigpulse",
        "https://patoma89.github.io/tunigpulse",
        "https://www.nvidia.com/",
        "https://www.amd.com/",
        "https://www.intel.com/",
        "https://www.realtek.com/",
        "https://zentimings.com/",
        "https://github.com/irusanov/ZenTimings",
    ];
    ALLOWED_PREFIXES.iter().any(|prefix| trimmed.starts_with(prefix))
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    use std::ffi::c_void;
    use std::iter::once;

    let trimmed = url.trim();
    if !is_allowed_external_url(trimmed) {
        return Err("Solo se permite abrir enlaces oficiales de TunigPulse o fabricantes de hardware verificados.".to_string());
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    let op: Vec<u16> = "open".encode_utf16().chain(once(0)).collect();
    let target: Vec<u16> = trimmed.encode_utf16().chain(once(0)).collect();
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1, // SW_SHOWNORMAL
        )
    };
    if rc <= 32 {
        return Err(format!("No se pudo abrir el navegador (ShellExecuteW={}).", rc));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_detects_newer_versions() {
        assert!(is_newer_version("1.0.0", "1.1.0"));
        assert!(is_newer_version("1.1.0", "v1.1.1"));
        assert!(is_newer_version("1.9.0", "2.0.0"));
        assert!(!is_newer_version("1.1.0", "1.1.0"));
        assert!(!is_newer_version("1.2.0", "1.1.9"));
    }

    #[test]
    fn update_url_guard_rejects_untrusted_domains() {
        assert!(is_valid_update_download_url(
            "https://github.com/Patoma89/tunigpulse/releases/download/v1.1.0/TunigPulse_1.1.0_x64-setup.exe"
        ));
        assert!(!is_valid_update_download_url(
            "https://evil.example.com/TunigPulse_1.1.0_x64-setup.exe"
        ));
        assert!(!is_valid_update_download_url(
            "https://github.com/Patoma89/tunigpulse/releases/download/v1.1.0/script.ps1"
        ));
    }

    #[test]
    fn external_url_guard_allows_official_vendors_only() {
        assert!(is_allowed_external_url("https://github.com/Patoma89/tunigpulse/releases"));
        assert!(is_allowed_external_url("https://www.nvidia.com/en-us/geforce/drivers/"));
        assert!(is_allowed_external_url("https://www.amd.com/en/support/download/drivers.html"));
        assert!(is_allowed_external_url("https://www.intel.com/content/www/us/en/download-center/home.html"));
        assert!(is_allowed_external_url("https://www.realtek.com/Download/List?cate_id=584"));
        assert!(is_allowed_external_url("https://zentimings.com/"));
        assert!(is_allowed_external_url("https://github.com/irusanov/ZenTimings/releases"));
        assert!(!is_allowed_external_url("https://untrusted.example.com/driver.exe"));
        assert!(!is_allowed_external_url("http://www.nvidia.com/"));
    }

    #[test]
    fn sha256_extraction_and_file_hashing_work() {
        let notes = r#"
### Checksums (SHA-256)
- `TunigPulse_1.3.0_x64-setup.exe`: `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`
- `tunigpulse-portable.exe`: `0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef`
"#;
        let extracted = extract_sha256_for_asset(
            notes,
            Some("https://github.com/Patoma89/tunigpulse/releases/download/v1.3.0/TunigPulse_1.3.0_x64-setup.exe"),
        );
        assert_eq!(
            extracted.as_deref(),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );

        let tmp = std::env::temp_dir().join("tunigpulse_sha_test.bin");
        fs::write(&tmp, b"").unwrap();
        let empty_sha = compute_file_sha256(&tmp).unwrap();
        assert_eq!(
            empty_sha,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let _ = fs::remove_file(&tmp);
    }

    #[test]
    fn latest_json_payload_parses_cleanly() {
        let json = r#"{"tagName":"v1.3.2","htmlUrl":"https://github.com/Patoma89/tunigpulse/releases/tag/v1.3.2","body":"Notas","publishedAt":"2026-12-01","installerUrl":"https://github.com/Patoma89/tunigpulse/releases/download/v1.3.2/TunigPulse_1.3.2_x64-setup.exe","expectedSha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"}"#;
        let parsed: PsReleasePayload = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.tag_name.as_deref(), Some("v1.3.2"));
        assert!(parsed.expected_sha256.is_some());
    }
}

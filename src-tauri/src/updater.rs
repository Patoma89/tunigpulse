use crate::powershell::run_powershell;
use serde::{Deserialize, Serialize};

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
    pub release_notes: String,
    pub published_at: String,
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
}

pub fn check_app_update() -> Result<AppUpdateInfo, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$rel = Invoke-RestMethod -Uri '{}' -Headers @{{ 'User-Agent' = 'TunigPulse-Updater' }} -TimeoutSec 10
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
}} | ConvertTo-Json -Depth 4 -Compress
"#,
        GITHUB_API_LATEST
    );

    let raw = run_powershell(&script)?;
    let payload: PsReleasePayload = serde_json::from_str(&raw)
        .map_err(|e| format!("Error leyendo respuesta de GitHub Releases: {}", e))?;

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

    Ok(AppUpdateInfo {
        current_version,
        latest_version: latest_clean,
        update_available,
        release_url: payload
            .html_url
            .unwrap_or_else(|| "https://github.com/Patoma89/tunigpulse/releases".to_string()),
        installer_url: payload.installer_url,
        release_notes: payload.body.unwrap_or_default(),
        published_at: published,
    })
}

pub fn download_and_launch_update(download_url: &str) -> Result<String, String> {
    if !is_valid_update_download_url(download_url) {
        return Err("URL de actualización bloqueada: solo se permiten instaladores oficiales de Patoma89/tunigpulse.".to_string());
    }

    let escaped = download_url.replace('\'', "''");
    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$dest = Join-Path $env:TEMP 'TunigPulse-Setup-Update.exe'
Invoke-WebRequest -Uri '{}' -OutFile $dest -UseBasicParsing -TimeoutSec 60
Start-Process -FilePath $dest
Write-Output $dest
"#,
        escaped
    );

    let path = run_powershell(&script)?;
    Ok(format!("Instalador descargado e iniciado desde {}", path))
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
    ];
    ALLOWED_PREFIXES.iter().any(|prefix| trimmed.starts_with(prefix))
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !is_allowed_external_url(trimmed) {
        return Err("Solo se permite abrir enlaces oficiales de TunigPulse o fabricantes de hardware verificados.".to_string());
    }
    let escaped = trimmed.replace('\'', "''");
    run_powershell(&format!("Start-Process '{}'", escaped))?;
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
        assert!(!is_allowed_external_url("https://untrusted.example.com/driver.exe"));
        assert!(!is_allowed_external_url("http://www.nvidia.com/"));
    }
}

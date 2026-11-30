use crate::powershell::run_powershell;
use crate::security::{
    has_rollback_entry, record_rollback_if_absent, revert_rollback_entry, RegistryBackupItem,
    RollbackActionKind, RollbackEntry,
};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::process::Command;
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const MULTIMEDIA_PROFILE_KEY: &str =
    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkAdapterInfo {
    pub interface_index: u32,
    pub name: String,
    pub description: String,
    pub media_type: String,
    pub link_speed_mbps: u64,
    pub is_virtual_vpn: bool,
    pub wifi_band: Option<String>,
    pub current_dns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkAuditState {
    pub primary_adapter: Option<NetworkAdapterInfo>,
    pub adapters: Vec<NetworkAdapterInfo>,
    pub active_vpn_names: Vec<String>,
    pub ethernet_100mbps_trap: bool,
    pub wifi_24ghz_trap: bool,
    pub throttling_disabled: bool,
    pub has_throttling_rollback: bool,
    pub has_dns_rollback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PingNodeResult {
    pub label: String,
    pub host: String,
    pub region: String,
    pub min_ms: f64,
    pub avg_ms: f64,
    pub max_ms: f64,
    pub jitter_ms: f64,
    pub packet_loss_percent: f64,
    pub reachable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsBenchmarkResult {
    pub provider_name: String,
    pub primary_ip: String,
    pub secondary_ip: String,
    pub avg_query_ms: Option<f64>,
    pub reachable: bool,
    pub is_current: bool,
}

pub fn is_vpn_adapter_name(name: &str, desc: &str) -> bool {
    let combined = format!("{} {}", name, desc).to_lowercase();
    let patterns = [
        "tailscale",
        "wireguard",
        "warp",
        "cloudflare",
        "radmin",
        "hamachi",
        "openvpn",
        "nordlynx",
        "zerotier",
        "tap-windows",
        "wintun",
        "cisco anyconnect",
        "fortinet",
        "protonvpn",
        "hyper-v virtual",
        "virtualbox",
        "vmware",
    ];
    patterns.iter().any(|p| combined.contains(p))
}

pub fn parse_link_speed_mbps(speed_bps: u64) -> u64 {
    speed_bps / 1_000_000
}

pub fn compute_jitter_ms(rtts: &[f64]) -> f64 {
    if rtts.len() < 2 {
        return 0.0;
    }
    let mut diffs = 0.0;
    for i in 1..rtts.len() {
        diffs += (rtts[i] - rtts[i - 1]).abs();
    }
    let avg = diffs / (rtts.len() - 1) as f64;
    (avg * 10.0).round() / 10.0
}

fn read_reg_dword(subkey: &str, value_name: &str) -> Option<u32> {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(subkey)
        .ok()?
        .get_value::<u32, _>(value_name)
        .ok()
}

fn write_reg_dword(subkey: &str, value_name: &str, val: u32) -> Result<(), String> {
    let (key, _) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .create_subkey(subkey)
        .map_err(|e| format!("Error abriendo {}: {}", subkey, e))?;
    key.set_value(value_name, &val)
        .map_err(|e| format!("Error escribiendo {}: {}", value_name, e))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsNetAdapter {
    interface_index: Option<u32>,
    name: Option<String>,
    description: Option<String>,
    physical_media_type: Option<String>,
    virtual_flag: Option<bool>,
    link_speed_bps: Option<u64>,
    dns_servers: Option<Vec<String>>,
    has_default_route: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsNetAudit {
    adapters: Option<Vec<PsNetAdapter>>,
    wifi_channel: Option<u32>,
}

pub fn get_network_audit() -> Result<NetworkAuditState, String> {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$defaultIdx = @(Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object RouteMetric | Select-Object -ExpandProperty InterfaceIndex)
$adapters = @(Get-NetAdapter | Where-Object { $_.Status -eq 'Up' } | ForEach-Object {
    $idx = [uint32]$_.ifIndex
    $dns = @(Get-DnsClientServerAddress -InterfaceIndex $idx -AddressFamily IPv4 | Select-Object -ExpandProperty ServerAddresses)
    [PSCustomObject]@{
        interfaceIndex = $idx
        name = "$($_.Name)"
        description = "$($_.InterfaceDescription)"
        physicalMediaType = "$($_.PhysicalMediaType)"
        virtualFlag = [bool]$_.Virtual
        linkSpeedBps = if ($null -ne $_.TransmitLinkSpeed) { [uint64]$_.TransmitLinkSpeed } elseif ($null -ne $_.ReceiveLinkSpeed) { [uint64]$_.ReceiveLinkSpeed } else { [uint64]0 }
        dnsServers = $dns
        hasDefaultRoute = ($defaultIdx -contains $idx)
    }
})

$wifiChan = $null
$wlanOut = netsh wlan show interfaces 2>$null
if ($wlanOut) {
    foreach ($line in $wlanOut) {
        if ($line -match '^\s*(Canal|Channel)\s*:\s*(\d+)') {
            $wifiChan = [uint32]$Matches[2]
            break
        }
    }
}

[PSCustomObject]@{
    adapters = $adapters
    wifiChannel = $wifiChan
} | ConvertTo-Json -Depth 5 -Compress
"#;

    let raw = run_powershell(script)?;
    let parsed: PsNetAudit = serde_json::from_str(&raw)
        .map_err(|e| format!("Error parseando adaptadores de red: {}", e))?;

    let wifi_band_from_chan = parsed.wifi_channel.map(|ch| {
        if ch <= 14 {
            "2.4 GHz".to_string()
        } else if ch <= 177 {
            "5 GHz".to_string()
        } else {
            "6 GHz".to_string()
        }
    });

    let mut adapters = Vec::new();
    let mut active_vpn_names = Vec::new();
    let mut primary_candidate_with_route: Option<NetworkAdapterInfo> = None;

    for a in parsed.adapters.unwrap_or_default() {
        let name = a.name.unwrap_or_default();
        let desc = a.description.unwrap_or_default();
        let phys = a.physical_media_type.unwrap_or_default().to_lowercase();
        let is_vpn = a.virtual_flag.unwrap_or(false) || is_vpn_adapter_name(&name, &desc);

        let is_wifi = phys.contains("802.11")
            || phys.contains("wireless")
            || name.to_lowercase().contains("wi-fi")
            || desc.to_lowercase().contains("wi-fi")
            || desc.to_lowercase().contains("wireless");

        let is_eth = !is_vpn && !is_wifi && (phys.contains("802.3") || name.to_lowercase().contains("ethernet"));

        let media_type = if is_vpn {
            "Virtual/VPN".to_string()
        } else if is_wifi {
            "Wi-Fi".to_string()
        } else if is_eth {
            "Ethernet".to_string()
        } else {
            "Other".to_string()
        };

        if is_vpn {
            active_vpn_names.push(format!("{} ({})", name, desc));
        }

        let info = NetworkAdapterInfo {
            interface_index: a.interface_index.unwrap_or(0),
            name,
            description: desc,
            media_type,
            link_speed_mbps: parse_link_speed_mbps(a.link_speed_bps.unwrap_or(0)),
            is_virtual_vpn: is_vpn,
            wifi_band: if is_wifi { wifi_band_from_chan.clone() } else { None },
            current_dns: a.dns_servers.unwrap_or_default(),
        };

        if !info.is_virtual_vpn && a.has_default_route.unwrap_or(false) && primary_candidate_with_route.is_none() {
            primary_candidate_with_route = Some(info.clone());
        }
        adapters.push(info);
    }

    let primary_adapter = primary_candidate_with_route
        .or_else(|| adapters.iter().find(|a| !a.is_virtual_vpn).cloned());

    let ethernet_100mbps_trap = primary_adapter
        .as_ref()
        .map(|a| a.media_type == "Ethernet" && a.link_speed_mbps > 0 && a.link_speed_mbps <= 100)
        .unwrap_or(false);

    let wifi_24ghz_trap = primary_adapter
        .as_ref()
        .and_then(|a| a.wifi_band.as_deref())
        .map(|b| b == "2.4 GHz")
        .unwrap_or(false);

    let throttling_disabled = read_reg_dword(MULTIMEDIA_PROFILE_KEY, "NetworkThrottlingIndex")
        .map(|v| v == 0xffffffff)
        .unwrap_or(false);

    Ok(NetworkAuditState {
        primary_adapter,
        adapters,
        active_vpn_names,
        ethernet_100mbps_trap,
        wifi_24ghz_trap,
        throttling_disabled,
        has_throttling_rollback: has_rollback_entry("network_throttling_off"),
        has_dns_rollback: has_rollback_entry("dns_override"),
    })
}

pub fn run_ping_jitter_test() -> Result<Vec<PingNodeResult>, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct PsPingNode {
        label: String,
        host: String,
        region: String,
        sent: usize,
        rtts: Vec<f64>,
    }

    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$targets = @(
    @{ label = 'Cloudflare Edge'; host = '1.1.1.1'; region = 'Local / Anycast' },
    @{ label = 'Google Edge'; host = '8.8.8.8'; region = 'Local / Anycast' },
    @{ label = 'AWS São Paulo'; host = 'dynamodb.sa-east-1.amazonaws.com'; region = 'Brasil (Gaming SA)' },
    @{ label = 'Quad9'; host = '9.9.9.9'; region = 'Anycast' }
)
$ping = New-Object System.Net.NetworkInformation.Ping
$results = @()
foreach ($t in $targets) {
    $rtts = @()
    $sent = 6
    for ($i = 0; $i -lt $sent; $i++) {
        try {
            $reply = $ping.Send($t.host, 1500)
            if ($reply -and $reply.Status -eq [System.Net.NetworkInformation.IPStatus]::Success) {
                $rtts += [double]$reply.RoundtripTime
            }
        } catch {}
    }
    $results += [PSCustomObject]@{
        label = $t.label
        host = $t.host
        region = $t.region
        sent = $sent
        rtts = @($rtts)
    }
}
$ping.Dispose()
$results | ConvertTo-Json -Depth 4 -Compress
"#;

    let raw = run_powershell(script)?;
    let nodes: Vec<PsPingNode> = if raw.starts_with('[') {
        serde_json::from_str(&raw).map_err(|e| format!("Error parseando ping: {}", e))?
    } else {
        vec![serde_json::from_str(&raw).map_err(|e| format!("Error parseando ping: {}", e))?]
    };

    Ok(nodes
        .into_iter()
        .map(|n| {
            let received = n.rtts.len();
            let loss = if n.sent > 0 {
                (((n.sent - received) as f64 / n.sent as f64) * 1000.0).round() / 10.0
            } else {
                100.0
            };
            if received == 0 {
                PingNodeResult {
                    label: n.label,
                    host: n.host,
                    region: n.region,
                    min_ms: 0.0,
                    avg_ms: 0.0,
                    max_ms: 0.0,
                    jitter_ms: 0.0,
                    packet_loss_percent: 100.0,
                    reachable: false,
                }
            } else {
                let min_ms = n.rtts.iter().cloned().fold(f64::INFINITY, f64::min);
                let max_ms = n.rtts.iter().cloned().fold(0.0, f64::max);
                let avg_ms =
                    ((n.rtts.iter().sum::<f64>() / received as f64) * 10.0).round() / 10.0;
                let jitter_ms = compute_jitter_ms(&n.rtts);
                PingNodeResult {
                    label: n.label,
                    host: n.host,
                    region: n.region,
                    min_ms,
                    avg_ms,
                    max_ms,
                    jitter_ms,
                    packet_loss_percent: loss,
                    reachable: true,
                }
            }
        })
        .collect())
}

pub fn run_dns_benchmark() -> Result<Vec<DnsBenchmarkResult>, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct PsDnsBench {
        provider_name: String,
        primary_ip: String,
        secondary_ip: String,
        avg_query_ms: Option<f64>,
        reachable: bool,
    }

    let audit = get_network_audit().ok();
    let current_dns: Vec<String> = audit
        .and_then(|a| a.primary_adapter)
        .map(|p| p.current_dns)
        .unwrap_or_default();

    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$providers = @(
    @{ name = 'Cloudflare'; p1 = '1.1.1.1'; p2 = '1.0.0.1' },
    @{ name = 'Google'; p1 = '8.8.8.8'; p2 = '8.8.4.4' },
    @{ name = 'Quad9'; p1 = '9.9.9.9'; p2 = '149.112.112.112' },
    @{ name = 'AdGuard DNS'; p1 = '94.140.14.14'; p2 = '94.140.15.15' }
)
$domains = @('discord.com', 'steampowered.com', 'cloudflare.com')
$out = @()
foreach ($prov in $providers) {
    $times = @()
    foreach ($d in $domains) {
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $res = Resolve-DnsName -Name $d -Server $prov.p1 -DnsOnly -NoHostsFile -QuickTimeout -ErrorAction SilentlyContinue
        $sw.Stop()
        if ($res) {
            $times += [double]$sw.Elapsed.TotalMilliseconds
        }
    }
    $avg = $null
    $ok = $false
    if ($times.Count -gt 0) {
        $avg = [math]::Round(($times | Measure-Object -Average).Average, 1)
        $ok = $true
    }
    $out += [PSCustomObject]@{
        providerName = $prov.name
        primaryIp = $prov.p1
        secondaryIp = $prov.p2
        avgQueryMs = $avg
        reachable = $ok
    }
}
$out | ConvertTo-Json -Depth 4 -Compress
"#;

    let raw = run_powershell(script)?;
    let parsed: Vec<PsDnsBench> = if raw.starts_with('[') {
        serde_json::from_str(&raw).map_err(|e| format!("Error parseando DNS benchmark: {}", e))?
    } else {
        vec![serde_json::from_str(&raw).map_err(|e| format!("Error parseando DNS benchmark: {}", e))?]
    };

    let mut results: Vec<DnsBenchmarkResult> = parsed
        .into_iter()
        .map(|d| {
            let is_cur = current_dns.iter().any(|ip| ip == &d.primary_ip);
            DnsBenchmarkResult {
                provider_name: d.provider_name,
                primary_ip: d.primary_ip,
                secondary_ip: d.secondary_ip,
                avg_query_ms: d.avg_query_ms,
                reachable: d.reachable,
                is_current: is_cur,
            }
        })
        .collect();

    results.sort_by(|a, b| match (a.avg_query_ms, b.avg_query_ms) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });

    Ok(results)
}

pub fn apply_dns_provider(
    interface_index: u32,
    interface_alias: String,
    provider_name: String,
    servers: Vec<String>,
) -> Result<String, String> {
    let audit = get_network_audit()?;
    let target = audit
        .adapters
        .iter()
        .find(|a| a.interface_index == interface_index)
        .ok_or_else(|| "Adaptador de red no encontrado.".to_string())?;

    if target.is_virtual_vpn {
        return Err("No se permite cambiar DNS sobre un adaptador VPN/Virtual por seguridad del túnel.".to_string());
    }

    if servers.is_empty() {
        run_powershell(&format!(
            "Set-DnsClientServerAddress -InterfaceIndex {} -ResetServerAddresses -ErrorAction Stop",
            interface_index
        ))?;
        let _ = flush_dns_cache();
        return Ok(format!("DNS de '{}' restaurado a automático (DHCP).", interface_alias));
    }

    record_rollback_if_absent(RollbackEntry {
        id: "rb_dns_override".to_string(),
        tweak_id: "dns_override".to_string(),
        tweak_name: format!("DNS Personalizado ({})", interface_alias),
        category: "Red & Latencia".to_string(),
        applied_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        summary: if target.current_dns.is_empty() {
            "DNS previo: Automático / DHCP".to_string()
        } else {
            format!("DNS previo: {}", target.current_dns.join(", "))
        },
        action: RollbackActionKind::DnsConfig {
            interface_index,
            interface_alias: interface_alias.clone(),
            previous_dns_servers: target.current_dns.clone(),
        },
    })?;

    let joined = servers
        .iter()
        .map(|s| format!("'{}'", s.replace('\'', "")))
        .collect::<Vec<_>>()
        .join(",");
    run_powershell(&format!(
        "Set-DnsClientServerAddress -InterfaceIndex {} -ServerAddresses @({}) -ErrorAction Stop",
        interface_index, joined
    ))?;
    let _ = flush_dns_cache();

    Ok(format!(
        "DNS {} ({}) aplicado en '{}' y caché DNS limpiada.",
        provider_name,
        servers.join(", "),
        interface_alias
    ))
}

pub fn set_network_throttling_tweak(disable_throttling: bool) -> Result<String, String> {
    if !disable_throttling && has_rollback_entry("network_throttling_off") {
        return revert_rollback_entry("network_throttling_off");
    }

    if disable_throttling {
        let prev_throttle = read_reg_dword(MULTIMEDIA_PROFILE_KEY, "NetworkThrottlingIndex");
        let prev_resp = read_reg_dword(MULTIMEDIA_PROFILE_KEY, "SystemResponsiveness");
        record_rollback_if_absent(RollbackEntry {
            id: "rb_network_throttling_off".to_string(),
            tweak_id: "network_throttling_off".to_string(),
            tweak_name: "NetworkThrottlingIndex Off".to_string(),
            category: "Red & Latencia".to_string(),
            applied_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            summary: format!(
                "Valor previo NetworkThrottlingIndex: {}",
                prev_throttle
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "Default (10)".to_string())
            ),
            action: RollbackActionKind::RegistryBatch {
                items: vec![
                    RegistryBackupItem {
                        hive: "HKLM".to_string(),
                        subkey: MULTIMEDIA_PROFILE_KEY.to_string(),
                        value_name: "NetworkThrottlingIndex".to_string(),
                        value_kind: "dword".to_string(),
                        previous_dword: prev_throttle,
                        previous_string: None,
                    },
                    RegistryBackupItem {
                        hive: "HKLM".to_string(),
                        subkey: MULTIMEDIA_PROFILE_KEY.to_string(),
                        value_name: "SystemResponsiveness".to_string(),
                        value_kind: "dword".to_string(),
                        previous_dword: prev_resp,
                        previous_string: None,
                    },
                ],
            },
        })?;

        write_reg_dword(MULTIMEDIA_PROFILE_KEY, "NetworkThrottlingIndex", 0xffffffff)?;
        write_reg_dword(MULTIMEDIA_PROFILE_KEY, "SystemResponsiveness", 10)?;
        Ok("Estrangulamiento multimedia (NetworkThrottlingIndex) desactivado manteniendo SystemResponsiveness = 10.".to_string())
    } else {
        write_reg_dword(MULTIMEDIA_PROFILE_KEY, "NetworkThrottlingIndex", 10)?;
        write_reg_dword(MULTIMEDIA_PROFILE_KEY, "SystemResponsiveness", 20)?;
        Ok("NetworkThrottlingIndex restaurado al valor estándar de Windows.".to_string())
    }
}

pub fn flush_dns_cache() -> Result<String, String> {
    let out = Command::new("ipconfig")
        .arg("/flushdns")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Error ejecutando ipconfig /flushdns: {}", e))?;
    if !out.status.success() {
        return Err("No se pudo limpiar la caché DNS.".to_string());
    }
    Ok("Caché DNS de Windows limpiada correctamente.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jitter_calculation_is_accurate() {
        assert_eq!(compute_jitter_ms(&[20.0, 22.0, 18.0, 20.0]), 2.7);
        assert_eq!(compute_jitter_ms(&[15.0]), 0.0);
    }

    #[test]
    fn vpn_adapter_detector_catches_common_vpns() {
        assert!(is_vpn_adapter_name("Tailscale", "Tailscale Tunnel"));
        assert!(is_vpn_adapter_name("Radmin VPN", "Famatech Radmin VPN Ethernet Adapter"));
        assert!(is_vpn_adapter_name("CloudflareWARP", "WireGuard Tunnel"));
        assert!(!is_vpn_adapter_name("Ethernet", "Realtek PCIe 2.5GbE Family Controller"));
    }
}

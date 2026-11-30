use crate::models::{
    AudioDeviceInfo, ChassisType, CpuArchClass, CpuProfile, CpuVendor, DiskInfo, GpuInfo,
    MinidumpInfo, MonitorInfo, MotherboardProfile, OsProfile, PowerAndGamingConfig, RamModuleInfo,
    RamProfile, SystemProfile,
};
use crate::powershell::run_powershell;
use chrono::{DateTime, Local};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use sysinfo::{Disks, System};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsProbeOutput {
    cpu_name: Option<String>,
    cpu_base_mhz: Option<u32>,
    cpu_socket: Option<String>,
    cpu_l2_kb: Option<u32>,
    cpu_l3_kb: Option<u32>,
    cpu_virt_enabled: Option<bool>,
    physical_cores: Option<usize>,
    logical_cores: Option<usize>,
    mb_manufacturer: Option<String>,
    mb_product: Option<String>,
    bios_vendor: Option<String>,
    bios_version: Option<String>,
    bios_date: Option<String>,
    secure_boot_enabled: Option<bool>,
    tpm_present: Option<bool>,
    chassis_types: Option<Vec<u16>>,
    has_battery: Option<bool>,
    ram_total_slots: Option<usize>,
    ram_modules: Option<Vec<PsRamModule>>,
    gpus: Option<Vec<PsGpu>>,
    disks: Option<Vec<PsDisk>>,
    monitors: Option<Vec<PsMonitor>>,
    audio_devices: Option<Vec<PsAudioDevice>>,
    power_scheme_line: Option<String>,
    pagefile_names: Option<Vec<String>>,
    vbs_status: Option<u32>,
    amd_ppm_ok: Option<bool>,
    amd_3dvcache_running: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsAudioDevice {
    name: Option<String>,
    manufacturer: Option<String>,
    status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsRamModule {
    manufacturer: Option<String>,
    part_number: Option<String>,
    capacity_bytes: Option<u64>,
    configured_speed: Option<u32>,
    rated_speed: Option<u32>,
    smbios_type: Option<u32>,
    memory_type: Option<u32>,
    device_locator: Option<String>,
    bank_label: Option<String>,
    voltage_mv: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsGpu {
    name: Option<String>,
    vram_bytes: Option<u64>,
    driver_version: Option<String>,
    driver_date: Option<String>,
    rebar_enabled: Option<bool>,
    pcie_link_info: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsDisk {
    model: Option<String>,
    media_type: Option<String>,
    bus_type: Option<String>,
    health_status: Option<String>,
    size_bytes: Option<u64>,
    mount_points: Option<Vec<String>>,
    wear_percent: Option<u32>,
    temperature_c: Option<i32>,
    read_errors: Option<u64>,
    write_errors: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsMonitor {
    device_name: Option<String>,
    friendly_name: Option<String>,
    is_primary: Option<bool>,
    width: Option<u32>,
    height: Option<u32>,
    current_hz: Option<u32>,
    max_supported_hz: Option<u32>,
}

pub fn classify_cpu(name: &str) -> (CpuVendor, CpuArchClass) {
    let upper = name.to_uppercase();

    if upper.contains("AMD") || upper.contains("RYZEN") || upper.contains("EPYC") {
        let vendor = CpuVendor::Amd;
        // Dual-CCD X3D chips require Core Parking via Balanced plan + Game Bar + 3D V-Cache svc
        if upper.contains("9950X3D")
            || upper.contains("9900X3D")
            || upper.contains("7950X3D")
            || upper.contains("7900X3D")
        {
            return (vendor, CpuArchClass::AmdRyzenX3DDualCcd);
        }
        if upper.contains("X3D") {
            return (vendor, CpuArchClass::AmdRyzenX3D);
        }
        // Check for Ryzen 3000 - 9000 series (CPPC2 / Precision Boost 2)
        if upper.contains("RYZEN") && has_ryzen_modern_series(&upper) {
            return (vendor, CpuArchClass::AmdRyzenModern);
        }
        return (vendor, CpuArchClass::Standard);
    }

    if upper.contains("INTEL") || upper.contains("CORE") {
        let vendor = CpuVendor::Intel;
        if upper.contains("CORE ULTRA")
            || upper.contains("12TH GEN")
            || upper.contains("13TH GEN")
            || upper.contains("14TH GEN")
            || upper.contains("-12")
            || upper.contains("-13")
            || upper.contains("-14")
        {
            return (vendor, CpuArchClass::IntelHybrid);
        }
        return (vendor, CpuArchClass::Standard);
    }

    (CpuVendor::Other, CpuArchClass::Standard)
}

fn has_ryzen_modern_series(upper: &str) -> bool {
    let bytes = upper.as_bytes();
    for i in 0..bytes.len() {
        let b = bytes[i];
        if (b'3'..=b'9').contains(&b) && i + 3 < bytes.len() {
            let prev_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let d1 = bytes[i + 1].is_ascii_digit();
            let d2 = bytes[i + 2].is_ascii_digit();
            let d3 = bytes[i + 3].is_ascii_digit();
            let next_ok = i + 4 >= bytes.len() || !bytes[i + 4].is_ascii_digit();
            if prev_ok && d1 && d2 && d3 && next_ok {
                return true;
            }
        }
    }
    false
}

fn decode_memory_type(smbios: u32, legacy: u32) -> String {
    match smbios {
        24 => "DDR3".to_string(),
        26 => "DDR4".to_string(),
        27 => "LPDDR".to_string(),
        28 => "LPDDR2".to_string(),
        29 => "LPDDR3".to_string(),
        30 => "LPDDR4".to_string(),
        34 => "DDR5".to_string(),
        35 => "LPDDR5".to_string(),
        _ => match legacy {
            24 => "DDR3".to_string(),
            26 => "DDR4".to_string(),
            _ => "RAM".to_string(),
        },
    }
}

fn extract_channel_token(locator: &str, bank: &str) -> Option<String> {
    let combined = format!("{} {}", locator, bank).to_uppercase();
    // Look for standard patterns: A1/A2/B1/B2 or ChannelA / ChannelB / CH_A / CH_B
    for token in combined.split(|c: char| !c.is_ascii_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        if token.starts_with("DIMM") && token.len() >= 6 {
            let suffix = &token[4..];
            if suffix.starts_with('A') || suffix.starts_with('B') || suffix.starts_with('C') || suffix.starts_with('D') {
                return Some(suffix[0..1].to_string());
            }
        }
        if token.len() == 2 {
            let bytes = token.as_bytes();
            if (b'A'..=b'D').contains(&bytes[0]) && (b'0'..=b'4').contains(&bytes[1]) {
                return Some(char::from(bytes[0]).to_string());
            }
        }
        if token.starts_with("CHANNEL") && token.len() >= 8 {
            return Some(token[7..8].to_string());
        }
        if token.starts_with("CHA") || token.starts_with("CHB") {
            return Some(token[2..3].to_string());
        }
    }
    None
}

fn parse_power_scheme(line: &str) -> (String, String, String) {
    let mut guid = String::new();
    for part in line.split_whitespace() {
        let trimmed = part.trim_matches(|c: char| !c.is_ascii_hexdigit() && c != '-');
        if trimmed.len() == 36
            && trimmed.chars().nth(8) == Some('-')
            && trimmed.chars().nth(13) == Some('-')
            && trimmed.chars().nth(18) == Some('-')
            && trimmed.chars().nth(23) == Some('-')
        {
            guid = trimmed.to_lowercase();
            break;
        }
    }

    let name = if let (Some(start), Some(end)) = (line.rfind('('), line.rfind(')')) {
        if end > start {
            line[start + 1..end].trim().to_string()
        } else {
            "Desconocido".to_string()
        }
    } else {
        "Desconocido".to_string()
    };

    let plan_kind = match guid.as_str() {
        "381b4222-f694-41f0-9685-ff5bb260df2e" => "Balanced",
        "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" => "HighPerformance",
        "e9a42b02-d5df-448d-aa00-03f14749eb61" => "UltimatePerformance",
        "a1841308-3541-4fab-bc81-f71556f20b4a" => "PowerSaver",
        "9897998c-92de-4669-853f-b7cd3ecb2790" => "AmdRyzenBalanced",
        _ => {
            let lower = name.to_lowercase();
            if lower.contains("equilibrado") || lower.contains("balanced") {
                "Balanced"
            } else if lower.contains("máximo") || lower.contains("maximo") || lower.contains("ultimate") {
                "UltimatePerformance"
            } else if lower.contains("alto") || lower.contains("high") {
                "HighPerformance"
            } else if lower.contains("economizador") || lower.contains("saver") {
                "PowerSaver"
            } else {
                "Custom"
            }
        }
    }
    .to_string();

    (guid, name, plan_kind)
}

fn read_registry_u32(root: winreg::HKEY, subkey: &str, value_name: &str) -> Option<u32> {
    let hk = RegKey::predef(root);
    let key = hk.open_subkey(subkey).ok()?;
    key.get_value::<u32, _>(value_name).ok()
}

fn count_startup_entries() -> usize {
    let mut count = 0usize;
    let run_paths = [
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run"),
        (HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Run"),
        (HKEY_LOCAL_MACHINE, r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"),
    ];
    for (root, path) in run_paths {
        if let Ok(key) = RegKey::predef(root).open_subkey(path) {
            count += key.enum_values().filter_map(Result::ok).count();
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        let startup_dir = Path::new(&appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
        if let Ok(entries) = fs::read_dir(startup_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name != "desktop.ini" {
                    count += 1;
                }
            }
        }
    }
    count
}

fn collect_minidumps() -> Vec<MinidumpInfo> {
    let dir = Path::new(r"C:\Windows\Minidump");
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut list: Vec<(std::time::SystemTime, MinidumpInfo)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()).map(|s| s.eq_ignore_ascii_case("dmp")).unwrap_or(false) {
            if let Ok(meta) = entry.metadata() {
                let modified = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                let dt: DateTime<Local> = modified.into();
                list.push((
                    modified,
                    MinidumpInfo {
                        file_name: entry.file_name().to_string_lossy().to_string(),
                        modified_at: dt.format("%Y-%m-%d %H:%M").to_string(),
                        size_kb: meta.len() / 1024,
                    },
                ));
            }
        }
    }
    list.sort_by(|a, b| b.0.cmp(&a.0));
    list.into_iter().take(5).map(|(_, info)| info).collect()
}

pub fn collect_system_profile() -> Result<SystemProfile, String> {
    let ps_script = r#"
$ErrorActionPreference = 'SilentlyContinue'

$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
$baseboard = Get-CimInstance Win32_BaseBoard | Select-Object -First 1
$bios = Get-CimInstance Win32_BIOS | Select-Object -First 1
$enclosure = Get-CimInstance Win32_SystemEnclosure | Select-Object -First 1
$battery = Get-CimInstance Win32_Battery | Select-Object -First 1
$memArray = Get-CimInstance Win32_PhysicalMemoryArray | Select-Object -First 1
$mems = @(Get-CimInstance Win32_PhysicalMemory)

$secureBoot = $null
try { $secureBoot = [bool](Confirm-SecureBootUEFI) } catch {}
$tpmPresent = $null
try {
    $t = Get-Tpm -ErrorAction SilentlyContinue
    if ($t) { $tpmPresent = [bool]$t.TpmPresent }
} catch {}

$biosDateStr = ""
if ($bios -and $bios.ReleaseDate) {
    try { $biosDateStr = ([DateTime]$bios.ReleaseDate).ToString("yyyy-MM-dd") } catch { $biosDateStr = "$($bios.ReleaseDate)" }
}

$audioDevices = @(Get-CimInstance Win32_SoundDevice | ForEach-Object {
    [PSCustomObject]@{
        name = if ($_.Name) { "$($_.Name)".Trim() } else { "Audio Device" }
        manufacturer = if ($_.Manufacturer) { "$($_.Manufacturer)".Trim() } else { "Unknown" }
        status = if ($_.Status) { "$($_.Status)".Trim() } else { "OK" }
    }
})

$ramModules = @($mems | ForEach-Object {
    [PSCustomObject]@{
        manufacturer = if ($_.Manufacturer) { "$($_.Manufacturer)".Trim() } else { "Unknown" }
        partNumber = if ($_.PartNumber) { "$($_.PartNumber)".Trim() } else { "Unknown" }
        capacityBytes = [uint64]$_.Capacity
        configuredSpeed = [uint32]$_.ConfiguredClockSpeed
        ratedSpeed = [uint32]$_.Speed
        smbiosType = [uint32]$_.SMBIOSMemoryType
        memoryType = [uint32]$_.MemoryType
        deviceLocator = if ($_.DeviceLocator) { "$($_.DeviceLocator)".Trim() } else { "" }
        bankLabel = if ($_.BankLabel) { "$($_.BankLabel)".Trim() } else { "" }
        voltageMv = if ($_.ConfiguredVoltage -and $_.ConfiguredVoltage -gt 0) { [uint32]$_.ConfiguredVoltage } else { $null }
    }
})

# GPU list + accurate >4GB VRAM from display registry class
$gpuRegEntries = @(Get-ChildItem 'HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}' -ErrorAction SilentlyContinue |
    Where-Object { $_.PSChildName -match '^\d{4}$' } |
    ForEach-Object { Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue })

$gpus = @(Get-CimInstance Win32_VideoController | Where-Object { $_.Name -and $_.Name -notmatch 'Microsoft Basic Display' } | ForEach-Object {
    $vcName = "$($_.Name)"
    $pnpId = "$($_.PNPDeviceID)"
    $regMatch = $gpuRegEntries | Where-Object {
        ($_.DriverDesc -eq $vcName) -or ($_.MatchingDeviceId -and $pnpId -like "*$($_.MatchingDeviceId)*")
    } | Select-Object -First 1

    $vram = [uint64]0
    if ($regMatch -and $regMatch.'HardwareInformation.qwMemorySize') {
        $vram = [uint64]$regMatch.'HardwareInformation.qwMemorySize'
    } elseif ($_.AdapterRAM) {
        $vram = [uint64]$_.AdapterRAM
    }

    $drvDate = ""
    if ($_.DriverDate) {
        try { $drvDate = ([DateTime]$_.DriverDate).ToString("yyyy-MM-dd") } catch { $drvDate = "$($_.DriverDate)" }
    }

    $rebar = $null
    $pcieInfo = $null
    if ($pnpId -and $pnpId -like 'PCI\*') {
        try {
            $res = Get-PnpDeviceProperty -InstanceId $pnpId -KeyName 'DEVPKEY_Device_LocationInfo' -ErrorAction SilentlyContinue
            if ($res -and $res.Data) { $pcieInfo = "$($res.Data)" }
            $memRes = Get-CimInstance Win32_DeviceMemoryAddress -ErrorAction SilentlyContinue
            # ReBAR check via large BAR (>256MB) assigned to this PCI GPU
            $assoc = Get-CimAssociatedInstance -InputObject (Get-CimInstance Win32_PnPEntity -Filter "DeviceID='$($pnpId.Replace('\','\\'))'" -ErrorAction SilentlyContinue) -ResultClassName Win32_DeviceMemoryAddress -ErrorAction SilentlyContinue
            if ($assoc) {
                $maxBarMb = 0
                foreach ($a in $assoc) {
                    $sz = ([uint64]$a.EndingAddress - [uint64]$a.StartingAddress) / 1MB
                    if ($sz -gt $maxBarMb) { $maxBarMb = $sz }
                }
                if ($maxBarMb -ge 1024) { $rebar = $true }
                elseif ($maxBarMb -gt 0 -and $maxBarMb -le 512) { $rebar = $false }
            }
        } catch {}
    }

    [PSCustomObject]@{
        name = $vcName
        vramBytes = $vram
        driverVersion = if ($_.DriverVersion) { "$($_.DriverVersion)" } else { "Unknown" }
        driverDate = $drvDate
        rebarEnabled = $rebar
        pcieLinkInfo = $pcieInfo
    }
})

# Physical Disks + SMART Reliability + Mount Points
$disks = @(Get-PhysicalDisk | ForEach-Object {
    $pd = $_
    $rel = $pd | Get-StorageReliabilityCounter -ErrorAction SilentlyContinue
    $mounts = @()
    try {
        $diskObj = Get-Disk | Where-Object { $_.SerialNumber -eq $pd.SerialNumber -or $_.FriendlyName -eq $pd.FriendlyName } | Select-Object -First 1
        if ($diskObj) {
            $mounts = @($diskObj | Get-Partition -ErrorAction SilentlyContinue | Where-Object { $_.DriveLetter } | ForEach-Object { "$($_.DriveLetter):\" })
        }
    } catch {}

    [PSCustomObject]@{
        model = "$($pd.FriendlyName)".Trim()
        mediaType = "$($pd.MediaType)"
        busType = "$($pd.BusType)"
        healthStatus = "$($pd.HealthStatus)"
        sizeBytes = [uint64]$pd.Size
        mountPoints = @($mounts | Select-Object -Unique)
        wearPercent = if ($rel -and $null -ne $rel.Wear) { [uint32]$rel.Wear } else { $null }
        temperatureC = if ($rel -and $null -ne $rel.Temperature -and $rel.Temperature -gt 0) { [int]$rel.Temperature } else { $null }
        readErrors = if ($rel -and $null -ne $rel.ReadErrorsTotal) { [uint64]$rel.ReadErrorsTotal } else { $null }
        writeErrors = if ($rel -and $null -ne $rel.WriteErrorsTotal) { [uint64]$rel.WriteErrorsTotal } else { $null }
    }
})

# Monitors (current Hz & max supported Hz at current resolution)
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Collections.Generic;

public class DisplayProbe {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct DEVMODE {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string dmDeviceName;
        public short dmSpecVersion;
        public short dmDriverVersion;
        public short dmSize;
        public short dmDriverExtra;
        public int dmFields;
        public int dmPositionX;
        public int dmPositionY;
        public int dmDisplayOrientation;
        public int dmDisplayFixedOutput;
        public short dmColor;
        public short dmDuplex;
        public short dmYResolution;
        public short dmTTOption;
        public short dmCollate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string dmFormName;
        public short dmLogPixels;
        public int dmBitsPerPel;
        public int dmPelsWidth;
        public int dmPelsHeight;
        public int dmDisplayFlags;
        public int dmDisplayFrequency;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct DISPLAY_DEVICE {
        public int cb;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)]
        public string DeviceName;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)]
        public string DeviceString;
        public int StateFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)]
        public string DeviceID;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)]
        public string DeviceKey;
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern bool EnumDisplaySettingsEx(string lpszDeviceName, int iModeNum, ref DEVMODE lpDevMode, int dwFlags);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern bool EnumDisplayDevices(string lpDevice, uint iDevNum, ref DISPLAY_DEVICE lpDisplayDevice, uint dwFlags);

    public class MonitorResult {
        public string deviceName;
        public string friendlyName;
        public bool isPrimary;
        public int width;
        public int height;
        public int currentHz;
        public int maxSupportedHz;
    }

    public static List<MonitorResult> GetMonitors() {
        var list = new List<MonitorResult>();
        DISPLAY_DEVICE d = new DISPLAY_DEVICE();
        d.cb = Marshal.SizeOf(d);
        for (uint id = 0; EnumDisplayDevices(null, id, ref d, 0); id++) {
            if ((d.StateFlags & 1) == 0) continue; // DISPLAY_DEVICE_ATTACHED_TO_DESKTOP
            DEVMODE cur = new DEVMODE();
            cur.dmSize = (short)Marshal.SizeOf(cur);
            if (!EnumDisplaySettingsEx(d.DeviceName, -1, ref cur, 0)) continue;

            DISPLAY_DEVICE mon = new DISPLAY_DEVICE();
            mon.cb = Marshal.SizeOf(mon);
            string friendly = d.DeviceString;
            if (EnumDisplayDevices(d.DeviceName, 0, ref mon, 0) && !string.IsNullOrWhiteSpace(mon.DeviceString)) {
                friendly = mon.DeviceString;
            }

            int maxHz = cur.dmDisplayFrequency;
            DEVMODE mode = new DEVMODE();
            mode.dmSize = (short)Marshal.SizeOf(mode);
            for (int m = 0; EnumDisplaySettingsEx(d.DeviceName, m, ref mode, 0); m++) {
                if (mode.dmPelsWidth == cur.dmPelsWidth && mode.dmPelsHeight == cur.dmPelsHeight) {
                    if (mode.dmDisplayFrequency > maxHz) maxHz = mode.dmDisplayFrequency;
                }
            }

            list.Add(new MonitorResult {
                deviceName = d.DeviceName,
                friendlyName = friendly,
                isPrimary = (d.StateFlags & 4) != 0,
                width = cur.dmPelsWidth,
                height = cur.dmPelsHeight,
                currentHz = cur.dmDisplayFrequency,
                maxSupportedHz = maxHz
            });
        }
        return list;
    }
}
"@ -ErrorAction SilentlyContinue

$monitors = @()
try {
    $monitors = @([DisplayProbe]::GetMonitors() | ForEach-Object {
        [PSCustomObject]@{
            deviceName = $_.deviceName
            friendlyName = $_.friendlyName
            isPrimary = $_.isPrimary
            width = [uint32]$_.width
            height = [uint32]$_.height
            currentHz = [uint32]$_.currentHz
            maxSupportedHz = [uint32]$_.maxSupportedHz
        }
    })
} catch {}

$powerSchemeLine = (powercfg /getactivescheme) -join " "
$pagefiles = @(Get-CimInstance Win32_PageFileUsage | ForEach-Object { "$($_.Name)" })
$dg = Get-CimInstance -Namespace root\Microsoft\Windows\DeviceGuard -ClassName Win32_DeviceGuard -ErrorAction SilentlyContinue | Select-Object -First 1
$vbsStatus = if ($dg -and $null -ne $dg.VirtualizationBasedSecurityStatus) { [uint32]$dg.VirtualizationBasedSecurityStatus } else { $null }

$amdPpmOk = $null
$amd3dSvc = $null
if ($cpu.Name -match 'AMD|Ryzen') {
    $ppmSvc = Get-Service -Name 'amdppm' -ErrorAction SilentlyContinue
    $amdPpmOk = ($null -ne $ppmSvc) -or ($null -ne (Get-CimInstance Win32_PnPSignedDriver -Filter "DeviceName LIKE '%AMD%GPIO%' OR DeviceName LIKE '%AMD%PSP%'" -ErrorAction SilentlyContinue | Select-Object -First 1))
    $vcacheSvc = Get-Service -Name 'amd3dvcacheSvc' -ErrorAction SilentlyContinue
    $amd3dSvc = ($null -ne $vcacheSvc -and $vcacheSvc.Status -eq 'Running')
}

$out = [PSCustomObject]@{
    cpuName = if ($cpu.Name) { "$($cpu.Name)".Trim() } else { "Unknown CPU" }
    cpuBaseMhz = if ($cpu.MaxClockSpeed) { [uint32]$cpu.MaxClockSpeed } else { 0 }
    cpuSocket = if ($cpu.SocketDesignation) { "$($cpu.SocketDesignation)".Trim() } else { "N/D" }
    cpuL2Kb = if ($cpu.L2CacheSize) { [uint32]$cpu.L2CacheSize } else { 0 }
    cpuL3Kb = if ($cpu.L3CacheSize) { [uint32]$cpu.L3CacheSize } else { 0 }
    cpuVirtEnabled = if ($null -ne $cpu.VirtualizationFirmwareEnabled) { [bool]$cpu.VirtualizationFirmwareEnabled } else { $null }
    physicalCores = if ($cpu.NumberOfCores) { [int]$cpu.NumberOfCores } else { 0 }
    logicalCores = if ($cpu.NumberOfLogicalProcessors) { [int]$cpu.NumberOfLogicalProcessors } else { 0 }
    mbManufacturer = if ($baseboard -and $baseboard.Manufacturer) { "$($baseboard.Manufacturer)".Trim() } else { "Unknown" }
    mbProduct = if ($baseboard -and $baseboard.Product) { "$($baseboard.Product)".Trim() } else { "Motherboard" }
    biosVendor = if ($bios -and $bios.Manufacturer) { "$($bios.Manufacturer)".Trim() } else { "Unknown" }
    biosVersion = if ($bios -and $bios.SMBIOSBIOSVersion) { "$($bios.SMBIOSBIOSVersion)".Trim() } else { "N/D" }
    biosDate = $biosDateStr
    secureBootEnabled = $secureBoot
    tpmPresent = $tpmPresent
    chassisTypes = @($enclosure.ChassisTypes)
    hasBattery = ($null -ne $battery)
    ramTotalSlots = if ($memArray -and $memArray.MemoryDevices) { [int]$memArray.MemoryDevices } else { 0 }
    ramModules = $ramModules
    gpus = $gpus
    disks = $disks
    monitors = $monitors
    audioDevices = $audioDevices
    powerSchemeLine = $powerSchemeLine
    pagefileNames = $pagefiles
    vbsStatus = $vbsStatus
    amdPpmOk = $amdPpmOk
    amd3dvcacheRunning = $amd3dSvc
}

$out | ConvertTo-Json -Depth 6 -Compress
"#;

    let raw_json = run_powershell(ps_script)?;
    let probe: PsProbeOutput = serde_json::from_str(&raw_json)
        .map_err(|e| format!("Failed to parse hardware probe JSON: {} | raw={}", e, &raw_json.chars().take(400).collect::<String>()))?;

    let mut sys = System::new();
    sys.refresh_cpu_all();
    sys.refresh_memory();

    let cpu_name = probe.cpu_name.unwrap_or_else(|| "Unknown CPU".to_string());
    let (vendor, arch_class) = classify_cpu(&cpu_name);
    let physical_cores = probe
        .physical_cores
        .filter(|&c| c > 0)
        .or_else(|| sys.physical_core_count())
        .unwrap_or(0);
    let logical_cores = probe
        .logical_cores
        .filter(|&c| c > 0)
        .unwrap_or_else(|| sys.cpus().len());

    let cpu = CpuProfile {
        name: cpu_name,
        vendor,
        arch_class,
        physical_cores,
        logical_cores,
        base_clock_mhz: probe.cpu_base_mhz.unwrap_or(0),
        socket: probe.cpu_socket.unwrap_or_else(|| "N/D".to_string()),
        l2_cache_kb: probe.cpu_l2_kb.unwrap_or(0),
        l3_cache_kb: probe.cpu_l3_kb.unwrap_or(0),
        virtualization_enabled: probe.cpu_virt_enabled,
        amd_chipset_driver_ok: probe.amd_ppm_ok,
        amd_3dvcache_service_running: probe.amd_3dvcache_running,
    };

    let motherboard = MotherboardProfile {
        manufacturer: probe.mb_manufacturer.unwrap_or_else(|| "Unknown".to_string()),
        product: probe.mb_product.unwrap_or_else(|| "Motherboard".to_string()),
        bios_vendor: probe.bios_vendor.unwrap_or_else(|| "Unknown".to_string()),
        bios_version: probe.bios_version.unwrap_or_else(|| "N/D".to_string()),
        bios_date: probe.bios_date.unwrap_or_default(),
        secure_boot_enabled: probe.secure_boot_enabled,
        tpm_present: probe.tpm_present,
    };

    // Chassis detection
    let chassis = if probe.has_battery.unwrap_or(false) {
        ChassisType::Laptop
    } else if let Some(types) = &probe.chassis_types {
        if types.iter().any(|t| matches!(t, 8 | 9 | 10 | 11 | 12 | 14 | 18 | 21 | 30 | 31 | 32)) {
            ChassisType::Laptop
        } else if types.iter().any(|t| matches!(t, 3 | 4 | 5 | 6 | 7 | 13 | 15 | 16 | 35)) {
            ChassisType::Desktop
        } else {
            ChassisType::Unknown
        }
    } else {
        ChassisType::Unknown
    };

    // RAM analysis
    let raw_modules = probe.ram_modules.unwrap_or_default();
    let mut modules: Vec<RamModuleInfo> = Vec::with_capacity(raw_modules.len());
    let mut total_ram_bytes = 0u64;
    let mut channels_seen: Vec<String> = Vec::new();

    for m in raw_modules {
        let cap_bytes = m.capacity_bytes.unwrap_or(0);
        total_ram_bytes += cap_bytes;
        let loc = m.device_locator.unwrap_or_default();
        let bank = m.bank_label.unwrap_or_default();
        if let Some(ch) = extract_channel_token(&loc, &bank) {
            channels_seen.push(ch);
        }
        modules.push(RamModuleInfo {
            manufacturer: m.manufacturer.unwrap_or_else(|| "Unknown".to_string()),
            part_number: m.part_number.unwrap_or_else(|| "Unknown".to_string()),
            capacity_gb: (cap_bytes as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0,
            configured_speed_mhz: m.configured_speed.unwrap_or(0),
            rated_speed_mhz: m.rated_speed.unwrap_or(0),
            memory_type: decode_memory_type(m.smbios_type.unwrap_or(0), m.memory_type.unwrap_or(0)),
            device_locator: loc,
            bank_label: bank,
            voltage_mv: m.voltage_mv,
        });
    }

    let module_count = modules.len();
    let total_ram_gb = if total_ram_bytes > 0 {
        (total_ram_bytes as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0
    } else {
        (sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0
    };

    let memory_type = modules
        .first()
        .map(|m| m.memory_type.clone())
        .unwrap_or_else(|| "RAM".to_string());
    let configured_speed_mhz = modules
        .iter()
        .map(|m| m.configured_speed_mhz)
        .filter(|&s| s > 0)
        .min()
        .unwrap_or(0);
    let rated_speed_mhz = modules
        .iter()
        .map(|m| m.rated_speed_mhz)
        .max()
        .unwrap_or(0);

    let total_slots = probe.ram_total_slots.unwrap_or(0);
    let unique_channels: std::collections::HashSet<&String> = channels_seen.iter().collect();
    let suspected_wrong_slots = module_count == 2
        && total_slots >= 4
        && channels_seen.len() == 2
        && unique_channels.len() == 1;

    let channel_mode = if module_count == 0 {
        "Unknown".to_string()
    } else if module_count == 1 || suspected_wrong_slots {
        "Single-Channel".to_string()
    } else if module_count >= 4 && unique_channels.len() >= 4 {
        "Quad-Channel".to_string()
    } else {
        "Dual-Channel".to_string()
    };

    let suspected_no_xmp = if configured_speed_mhz == 0 {
        false
    } else if rated_speed_mhz > configured_speed_mhz + 100 {
        true
    } else if chassis == ChassisType::Desktop && memory_type == "DDR4" && configured_speed_mhz <= 2400 {
        true
    } else {
        false
    };

    let ram = RamProfile {
        total_gb: total_ram_gb,
        module_count,
        total_slots: total_slots.max(module_count),
        memory_type,
        configured_speed_mhz,
        rated_speed_mhz,
        channel_mode,
        suspected_wrong_slots,
        suspected_no_xmp,
        modules,
    };

    // GPUs
    let gpus = probe
        .gpus
        .unwrap_or_default()
        .into_iter()
        .map(|g| GpuInfo {
            name: g.name.unwrap_or_else(|| "GPU".to_string()),
            vram_gb: (g.vram_bytes.unwrap_or(0) as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0,
            driver_version: g.driver_version.unwrap_or_else(|| "Unknown".to_string()),
            driver_date: g.driver_date.unwrap_or_default(),
            rebar_enabled: g.rebar_enabled,
            pcie_link_info: g.pcie_link_info,
        })
        .collect();

    // Volume free/total space map via sysinfo
    let sys_disks = Disks::new_with_refreshed_list();
    let mut vol_map: HashMap<String, (u64, u64)> = HashMap::new();
    for d in sys_disks.list() {
        let mp = d.mount_point().to_string_lossy().to_uppercase();
        vol_map.insert(mp, (d.total_space(), d.available_space()));
    }

    let mut ssd_mount_letters: Vec<String> = Vec::new();
    let mut hdd_mount_letters: Vec<String> = Vec::new();

    let disks: Vec<DiskInfo> = probe
        .disks
        .unwrap_or_default()
        .into_iter()
        .map(|d| {
            let mounts = d.mount_points.unwrap_or_default();
            let mut total_bytes = 0u64;
            let mut free_bytes = 0u64;
            let media_type = d.media_type.unwrap_or_else(|| "Unspecified".to_string());
            let bus_type = d.bus_type.unwrap_or_else(|| "Unknown".to_string());
            let is_ssd = media_type.eq_ignore_ascii_case("SSD") || bus_type.eq_ignore_ascii_case("NVMe");
            let is_hdd = media_type.eq_ignore_ascii_case("HDD");

            for m in &mounts {
                let key = m.to_uppercase();
                if let Some((t, f)) = vol_map.get(&key) {
                    total_bytes += *t;
                    free_bytes += *f;
                }
                if let Some(letter) = m.chars().next() {
                    if is_ssd {
                        ssd_mount_letters.push(letter.to_ascii_uppercase().to_string());
                    } else if is_hdd {
                        hdd_mount_letters.push(letter.to_ascii_uppercase().to_string());
                    }
                }
            }

            if total_bytes == 0 {
                total_bytes = d.size_bytes.unwrap_or(0);
            }

            let total_gb = (total_bytes as f64 / 1_000_000_000.0 * 10.0).round() / 10.0;
            let free_gb = (free_bytes as f64 / 1_000_000_000.0 * 10.0).round() / 10.0;
            let free_percent = if total_bytes > 0 {
                ((free_bytes as f64 / total_bytes as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };

            DiskInfo {
                model: d.model.unwrap_or_else(|| "Disk".to_string()),
                media_type: if bus_type.eq_ignore_ascii_case("NVMe") {
                    "NVMe SSD".to_string()
                } else {
                    media_type
                },
                bus_type,
                mount_points: mounts,
                total_gb,
                free_gb,
                free_percent,
                health_status: d.health_status.unwrap_or_else(|| "Unknown".to_string()),
                wear_percent: d.wear_percent,
                temperature_c: d.temperature_c,
                read_errors: d.read_errors,
                write_errors: d.write_errors,
            }
        })
        .collect();

    // Monitors
    let monitors: Vec<MonitorInfo> = probe
        .monitors
        .unwrap_or_default()
        .into_iter()
        .map(|m| MonitorInfo {
            device_name: m.device_name.unwrap_or_default(),
            friendly_name: m.friendly_name.unwrap_or_else(|| "Monitor".to_string()),
            is_primary: m.is_primary.unwrap_or(false),
            width: m.width.unwrap_or(0),
            height: m.height.unwrap_or(0),
            current_hz: m.current_hz.unwrap_or(60),
            max_supported_hz: m.max_supported_hz.unwrap_or(60),
        })
        .collect();

    // Power & Gaming config from Registry + powercfg
    let (active_plan_guid, active_plan_name, plan_kind) =
        parse_power_scheme(probe.power_scheme_line.as_deref().unwrap_or(""));

    let game_mode_enabled = read_registry_u32(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\GameBar",
        "AutoGameModeEnabled",
    )
    .map(|v| v == 1)
    .unwrap_or(true);

    let app_capture = read_registry_u32(
        HKEY_CURRENT_USER,
        r"System\GameConfigStore",
        "GameDVR_Enabled",
    )
    .unwrap_or(1);
    let dvr_policy = read_registry_u32(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Policies\Microsoft\Windows\GameDVR",
        "AllowGameDVR",
    )
    .unwrap_or(1);
    let hist_capture = read_registry_u32(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        "AppCaptureEnabled",
    )
    .unwrap_or(1);

    let game_dvr_background_recording = dvr_policy != 0 && (app_capture != 0 || hist_capture != 0);

    let hags_enabled = read_registry_u32(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
        "HwSchMode",
    )
    .map(|v| v == 2);

    let vbs_enabled = probe.vbs_status.map(|s| s == 2);

    let pagefile_locations = probe.pagefile_names.unwrap_or_default();
    let pagefile_on_hdd_when_ssd_exists = !ssd_mount_letters.is_empty()
        && pagefile_locations.iter().any(|pf| {
            pf.chars()
                .next()
                .map(|c| hdd_mount_letters.contains(&c.to_ascii_uppercase().to_string()))
                .unwrap_or(false)
        });

    let power_and_gaming = PowerAndGamingConfig {
        active_plan_guid,
        active_plan_name,
        plan_kind,
        game_mode_enabled,
        game_dvr_background_recording,
        hags_enabled,
        vbs_enabled,
        pagefile_on_hdd_when_ssd_exists,
        pagefile_locations,
        startup_app_count: count_startup_entries(),
    };

    let os = OsProfile {
        os_name: System::name().unwrap_or_else(|| "Windows".to_string()),
        os_version: System::long_os_version().unwrap_or_else(|| "Windows".to_string()),
        build_number: System::os_version().unwrap_or_default(),
        hostname: System::host_name().unwrap_or_else(|| "PC".to_string()),
        uptime_hours: (System::uptime() as f64 / 3600.0 * 10.0).round() / 10.0,
        chassis,
        minidumps: collect_minidumps(),
    };

    let audio_devices: Vec<AudioDeviceInfo> = probe
        .audio_devices
        .unwrap_or_default()
        .into_iter()
        .map(|a| AudioDeviceInfo {
            name: a.name.unwrap_or_else(|| "Audio Device".to_string()),
            manufacturer: a.manufacturer.unwrap_or_else(|| "Unknown".to_string()),
            status: a.status.unwrap_or_else(|| "OK".to_string()),
        })
        .collect();

    Ok(SystemProfile {
        scanned_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        cpu,
        motherboard,
        ram,
        gpus,
        disks,
        monitors,
        audio_devices,
        power_and_gaming,
        os,
    })
}

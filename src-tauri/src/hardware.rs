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
    pnp_device_id: Option<String>,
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
    power_on_hours: Option<u64>,
    temp_max_c: Option<i32>,
    start_stop_count: Option<u64>,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DisplayDeviceW {
    cb: u32,
    device_name: [u16; 32],
    device_string: [u16; 128],
    state_flags: u32,
    device_id: [u16; 128],
    device_key: [u16; 128],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct DevModeW {
    dm_device_name: [u16; 32],
    dm_spec_version: u16,
    dm_driver_version: u16,
    dm_size: u16,
    dm_driver_extra: u16,
    dm_fields: u32,
    dm_position_x: i32,
    dm_position_y: i32,
    dm_display_orientation: u32,
    dm_display_fixed_output: u32,
    dm_color: i16,
    dm_duplex: i16,
    dm_y_resolution: i16,
    dm_tt_option: i16,
    dm_collate: i16,
    dm_form_name: [u16; 32],
    dm_log_pixels: u16,
    dm_bits_per_pel: u32,
    dm_pels_width: u32,
    dm_pels_height: u32,
    dm_display_flags: u32,
    dm_display_frequency: u32,
    dm_icm_method: u32,
    dm_icm_intent: u32,
    dm_media_type: u32,
    dm_dither_type: u32,
    dm_reserved1: u32,
    dm_reserved2: u32,
    dm_panning_width: u32,
    dm_panning_height: u32,
}

fn wide_slice_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

/// Fast native Win32 monitor enumeration via `user32.dll` (replaces slow PowerShell `Add-Type` C# compile).
pub fn enumerate_monitors_native() -> Vec<MonitorInfo> {
    #[link(name = "user32")]
    extern "system" {
        fn EnumDisplayDevicesW(
            lp_device: *const u16,
            i_dev_num: u32,
            lp_display_device: *mut DisplayDeviceW,
            dw_flags: u32,
        ) -> i32;
        fn EnumDisplaySettingsExW(
            lpsz_device_name: *const u16,
            i_mode_num: u32,
            lp_dev_mode: *mut DevModeW,
            dw_flags: u32,
        ) -> i32;
    }

    const DISPLAY_DEVICE_ATTACHED_TO_DESKTOP: u32 = 0x0000_0001;
    const DISPLAY_DEVICE_PRIMARY_DEVICE: u32 = 0x0000_0004;
    const ENUM_CURRENT_SETTINGS: u32 = u32::MAX;

    let mut list = Vec::new();
    let mut id: u32 = 0;

    loop {
        let mut dev: DisplayDeviceW = unsafe { std::mem::zeroed() };
        dev.cb = std::mem::size_of::<DisplayDeviceW>() as u32;
        let ok = unsafe { EnumDisplayDevicesW(std::ptr::null(), id, &mut dev, 0) };
        if ok == 0 {
            break;
        }
        id += 1;

        if (dev.state_flags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) == 0 {
            continue;
        }

        let mut cur: DevModeW = unsafe { std::mem::zeroed() };
        cur.dm_size = std::mem::size_of::<DevModeW>() as u16;
        if unsafe {
            EnumDisplaySettingsExW(dev.device_name.as_ptr(), ENUM_CURRENT_SETTINGS, &mut cur, 0)
        } == 0
        {
            continue;
        }

        let mut friendly = wide_slice_to_string(&dev.device_string);
        let mut mon: DisplayDeviceW = unsafe { std::mem::zeroed() };
        mon.cb = std::mem::size_of::<DisplayDeviceW>() as u32;
        if unsafe { EnumDisplayDevicesW(dev.device_name.as_ptr(), 0, &mut mon, 0) } != 0 {
            let mon_str = wide_slice_to_string(&mon.device_string);
            if !mon_str.is_empty() {
                friendly = mon_str;
            }
        }

        let mut max_hz = cur.dm_display_frequency;
        let mut mode_idx: u32 = 0;
        loop {
            let mut mode: DevModeW = unsafe { std::mem::zeroed() };
            mode.dm_size = std::mem::size_of::<DevModeW>() as u16;
            if unsafe { EnumDisplaySettingsExW(dev.device_name.as_ptr(), mode_idx, &mut mode, 0) }
                == 0
            {
                break;
            }
            mode_idx += 1;
            if mode.dm_pels_width == cur.dm_pels_width
                && mode.dm_pels_height == cur.dm_pels_height
                && mode.dm_display_frequency > max_hz
            {
                max_hz = mode.dm_display_frequency;
            }
        }

        list.push(MonitorInfo {
            device_name: wide_slice_to_string(&dev.device_name),
            friendly_name: if friendly.is_empty() {
                "Monitor".to_string()
            } else {
                friendly
            },
            is_primary: (dev.state_flags & DISPLAY_DEVICE_PRIMARY_DEVICE) != 0,
            width: cur.dm_pels_width,
            height: cur.dm_pels_height,
            current_hz: cur.dm_display_frequency,
            max_supported_hz: max_hz,
        });
    }

    list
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

pub fn extract_channel_token(locator: &str, bank: &str) -> Option<String> {
    let combined = format!("{} {}", locator, bank).to_uppercase();
    let tokens: Vec<&str> = combined
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();

    // Detect Memory Controller ID (e.g. Controller0 / Controller1 / MC0 / MC1)
    let mut mc: Option<String> = None;
    for win in tokens.windows(2) {
        if (win[0] == "CONTROLLER" || win[0] == "MC")
            && win[1].len() == 1
            && matches!(win[1].as_bytes()[0], b'0'..=b'3')
        {
            mc = Some(format!("MC{}", win[1]));
            break;
        }
    }
    if mc.is_none() {
        for token in &tokens {
            if let Some(rest) = token.strip_prefix("CONTROLLER") {
                if rest.len() == 1 && matches!(rest.as_bytes()[0], b'0'..=b'3') {
                    mc = Some(format!("MC{}", rest));
                    break;
                }
            }
            if let Some(rest) = token.strip_prefix("MC") {
                if rest.len() == 1 && matches!(rest.as_bytes()[0], b'0'..=b'3') {
                    mc = Some(format!("MC{}", rest));
                    break;
                }
            }
        }
    }

    // Detect Channel token
    let mut ch: Option<String> = None;
    for win in tokens.windows(2) {
        if (win[0] == "CHANNEL" || win[0] == "CH") && win[1].len() == 1 {
            let b = win[1].as_bytes()[0];
            if matches!(b, b'A'..=b'D' | b'0'..=b'1') {
                ch = Some(win[1].to_string());
                break;
            }
        }
    }
    if ch.is_none() {
        for token in &tokens {
            if token.starts_with("CHANNEL") && token.len() >= 8 {
                ch = Some(token[7..8].to_string());
                break;
            }
            if (token.starts_with("CHA") || token.starts_with("CHB")) && token.len() >= 3 {
                ch = Some(token[2..3].to_string());
                break;
            }
            if token.starts_with("DIMM") && token.len() >= 6 {
                let bytes = token.as_bytes();
                if (b'A'..=b'D').contains(&bytes[4]) && bytes[5].is_ascii_digit() {
                    ch = Some(char::from(bytes[4]).to_string());
                    break;
                }
            }
            if token.len() == 2 {
                let bytes = token.as_bytes();
                // Match A1/A2/B1/B2 only (avoid C0 Controller / D0/D1 DIMM false positives)
                if matches!(bytes[0], b'A' | b'B') && (b'0'..=b'4').contains(&bytes[1]) {
                    ch = Some(char::from(bytes[0]).to_string());
                    break;
                }
            }
        }
    }

    match (mc, ch) {
        (Some(m), Some(c)) => Some(format!("{}:{}", m, c)),
        (Some(m), None) => Some(m),
        (None, Some(c)) => Some(c),
        (None, None) => None,
    }
}

pub fn detect_suspected_no_xmp(
    chassis: ChassisType,
    memory_type: &str,
    configured_mhz: u32,
    rated_mhz: u32,
    modules: &[RamModuleInfo],
) -> bool {
    if configured_mhz == 0 {
        return false;
    }
    if rated_mhz > configured_mhz + 100 {
        return true;
    }

    let part_numbers: Vec<String> = modules
        .iter()
        .map(|m| m.part_number.trim().to_uppercase())
        .collect();

    let speed_str = configured_mhz.to_string();
    let has_native_part_match = part_numbers
        .iter()
        .any(|p| !p.is_empty() && p != "UNKNOWN" && p.contains(&speed_str));

    if has_native_part_match {
        return false;
    }

    if chassis == ChassisType::Desktop {
        if memory_type == "DDR4" {
            if configured_mhz <= 2133 {
                return true;
            }
            if configured_mhz == 2400 {
                let xmp_hints = ["3000", "3200", "3600", "4000", "32C", "36C"];
                return part_numbers.iter().any(|p| {
                    p.is_empty() || p == "UNKNOWN" || xmp_hints.iter().any(|h| p.contains(h))
                });
            }
        } else if memory_type == "DDR5" && configured_mhz <= 4800 {
            return true;
        }
    }

    false
}

pub fn classify_rebar_from_bar_mb(max_bar_mb: Option<u64>) -> Option<bool> {
    match max_bar_mb {
        Some(mb) if mb >= 512 => Some(true),
        Some(mb) if mb > 0 && mb <= 256 => Some(false),
        _ => None,
    }
}

/// Queries the largest PCIe memory BAR (32-bit `ResType_Mem` or 64-bit `ResType_MemLarge`)
/// assigned to a PCI GPU via `cfgmgr32.dll`. WMI `Win32_DeviceMemoryAddress` omits
/// `ResType_MemLarge` (>4 GB BARs), which caused ReBAR on 8GB/12GB/16GB GPUs to appear disabled.
pub fn query_pci_max_bar_mb(pnp_device_id: &str) -> Option<u64> {
    use std::ffi::c_void;
    use std::iter::once;

    #[link(name = "cfgmgr32")]
    extern "system" {
        fn CM_Locate_DevNodeW(pdn_dev_inst: *mut u32, p_device_id: *const u16, ul_flags: u32) -> u32;
        fn CM_Get_First_Log_Conf(plc_log_conf: *mut *mut c_void, dn_dev_inst: u32, ul_flags: u32) -> u32;
        fn CM_Free_Log_Conf_Handle(lc_log_conf: *mut c_void) -> u32;
        fn CM_Get_Next_Res_Des(
            prd_res_des: *mut *mut c_void,
            rd_res_des: *mut c_void,
            for_resource: u32,
            p_resource_id: *mut u32,
            ul_flags: u32,
        ) -> u32;
        fn CM_Free_Res_Des_Handle(rd_res_des: *mut c_void) -> u32;
        fn CM_Get_Res_Des_Data_Size(pul_size: *mut u32, rd_res_des: *mut c_void, ul_flags: u32) -> u32;
        fn CM_Get_Res_Des_Data(rd_res_des: *mut c_void, buffer: *mut u8, buffer_len: u32, ul_flags: u32) -> u32;
    }

    const CR_SUCCESS: u32 = 0;
    const ALLOC_LOG_CONF: u32 = 0x0000_0002;
    const RES_TYPE_ALL: u32 = 0;
    const RES_TYPE_MEM: u32 = 1;
    const RES_TYPE_MEM_LARGE: u32 = 7;

    let trimmed = pnp_device_id.trim();
    if trimmed.is_empty() {
        return None;
    }
    let wide: Vec<u16> = trimmed.encode_utf16().chain(once(0)).collect();

    unsafe {
        let mut dev_inst: u32 = 0;
        if CM_Locate_DevNodeW(&mut dev_inst, wide.as_ptr(), 0) != CR_SUCCESS {
            return None;
        }
        let mut log_conf: *mut c_void = std::ptr::null_mut();
        if CM_Get_First_Log_Conf(&mut log_conf, dev_inst, ALLOC_LOG_CONF) != CR_SUCCESS
            || log_conf.is_null()
        {
            return None;
        }

        let mut max_bar_mb: u64 = 0;
        let mut cur = log_conf;
        let mut is_first = true;

        loop {
            let mut next: *mut c_void = std::ptr::null_mut();
            let mut res_type: u32 = 0;
            let rc = CM_Get_Next_Res_Des(&mut next, cur, RES_TYPE_ALL, &mut res_type, 0);
            if !is_first {
                CM_Free_Res_Des_Handle(cur);
            }
            is_first = false;
            if rc != CR_SUCCESS || next.is_null() {
                break;
            }
            cur = next;

            if res_type == RES_TYPE_MEM || res_type == RES_TYPE_MEM_LARGE {
                let mut sz: u32 = 0;
                if CM_Get_Res_Des_Data_Size(&mut sz, cur, 0) == CR_SUCCESS && sz >= 24 {
                    let mut buf = vec![0u8; sz as usize];
                    if CM_Get_Res_Des_Data(cur, buf.as_mut_ptr(), sz, 0) == CR_SUCCESS {
                        let base = u64::from_le_bytes(buf[8..16].try_into().ok()?);
                        let end = u64::from_le_bytes(buf[16..24].try_into().ok()?);
                        let mb = end.saturating_sub(base).saturating_add(1) / (1024 * 1024);
                        if mb > max_bar_mb {
                            max_bar_mb = mb;
                        }
                    }
                }
            }
        }

        CM_Free_Log_Conf_Handle(log_conf);
        if max_bar_mb > 0 {
            Some(max_bar_mb)
        } else {
            None
        }
    }
}

pub fn format_nvidia_wddm_version(gpu_name: &str, raw_version: &str) -> String {
    let lower = gpu_name.to_lowercase();
    if !(lower.contains("nvidia")
        || lower.contains("geforce")
        || lower.contains("quadro")
        || lower.contains("rtx"))
    {
        return raw_version.to_string();
    }

    let parts: Vec<&str> = raw_version.trim().split('.').collect();
    if parts.len() == 4
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        let combined = format!("{}{:0>4}", parts[2], parts[3]);
        if combined.len() >= 5 && combined.chars().all(|c| c.is_ascii_digit()) {
            let tail = &combined[combined.len() - 5..];
            return format!("{}.{}", &tail[..3], &tail[3..]);
        }
    }

    raw_version.to_string()
}

pub fn analyze_ram_channels(modules: &[RamModuleInfo], total_slots: usize) -> (String, bool) {
    if modules.is_empty() {
        return ("Unknown".to_string(), false);
    }
    if modules.len() == 1 {
        return ("Single-Channel".to_string(), false);
    }

    let channels: Vec<Option<String>> = modules
        .iter()
        .map(|m| extract_channel_token(&m.device_locator, &m.bank_label))
        .collect();

    let suspected_wrong_slots = if modules.len() == 2 && total_slots >= 4 {
        let same_locator = modules[0].device_locator.trim().eq_ignore_ascii_case(modules[1].device_locator.trim());
        match (&channels[0], &channels[1]) {
            // Identical DeviceLocator ("DIMM 1" + "DIMM 1") means per-channel numbering, which is Dual-Channel
            (Some(c0), Some(c1)) if !same_locator && c0 == c1 => true,
            _ => false,
        }
    } else {
        false
    };

    let unique_channels: std::collections::HashSet<&str> = channels
        .iter()
        .filter_map(|c| c.as_deref())
        .collect();

    let channel_mode = if suspected_wrong_slots {
        "Single-Channel".to_string()
    } else if modules.len() >= 4 && unique_channels.len() >= 4 {
        "Quad-Channel".to_string()
    } else {
        "Dual-Channel".to_string()
    };

    (channel_mode, suspected_wrong_slots)
}

pub fn is_gamedvr_background_recording_active(
    allow_policy: Option<u32>,
    app_capture_enabled: Option<u32>,
    historical_capture_enabled: Option<u32>,
) -> bool {
    if allow_policy == Some(0) {
        return false;
    }
    app_capture_enabled == Some(1) || historical_capture_enabled == Some(1)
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

fn count_enabled_startup_entries() -> usize {
    crate::gaming::list_startup_items()
        .into_iter()
        .filter(|item| item.enabled)
        .count()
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
    list.sort_by_key(|a| std::cmp::Reverse(a.0));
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

    $pcieInfo = $null
    if ($pnpId -and $pnpId -like 'PCI\*') {
        try {
            $res = Get-PnpDeviceProperty -InstanceId $pnpId -KeyName 'DEVPKEY_Device_LocationInfo' -ErrorAction SilentlyContinue
            if ($res -and $res.Data) { $pcieInfo = "$($res.Data)" }
        } catch {}
    }

    [PSCustomObject]@{
        name = $vcName
        vramBytes = $vram
        driverVersion = if ($_.DriverVersion) { "$($_.DriverVersion)" } else { "Unknown" }
        driverDate = $drvDate
        pnpDeviceId = $pnpId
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
        powerOnHours = if ($rel -and $null -ne $rel.PowerOnHours) { [uint64]$rel.PowerOnHours } else { $null }
        tempMaxC = if ($rel -and $null -ne $rel.TemperatureMax -and $rel.TemperatureMax -gt 0) { [int]$rel.TemperatureMax } else { $null }
        startStopCount = if ($rel -and $null -ne $rel.StartStopCycleCount) { [uint64]$rel.StartStopCycleCount } else { $null }
    }
})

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
        .map_err(|e| format!("Failed to parse hardware probe JSON: {} | raw={}", e, raw_json.chars().take(400).collect::<String>()))?;

    let mut sys = System::new();
    sys.refresh_cpu_all();
    sys.refresh_memory();

    let cpu_name = probe.cpu_name.unwrap_or_else(|| "Unknown CPU".to_string());
    let (vendor, arch_class) = classify_cpu(&cpu_name);
    let physical_cores = probe
        .physical_cores
        .filter(|&c| c > 0)
        .or_else(System::physical_core_count)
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

    for m in raw_modules {
        let cap_bytes = m.capacity_bytes.unwrap_or(0);
        total_ram_bytes += cap_bytes;
        let loc = m.device_locator.unwrap_or_default();
        let bank = m.bank_label.unwrap_or_default();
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
    let (channel_mode, suspected_wrong_slots) = analyze_ram_channels(&modules, total_slots);

    let suspected_no_xmp = detect_suspected_no_xmp(
        chassis,
        &memory_type,
        configured_speed_mhz,
        rated_speed_mhz,
        &modules,
    );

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
        .map(|g| {
            let gpu_name = g.name.unwrap_or_else(|| "GPU".to_string());
            let raw_ver = g.driver_version.unwrap_or_else(|| "Unknown".to_string());
            let rebar_enabled = g
                .pnp_device_id
                .as_deref()
                .filter(|id| id.to_ascii_uppercase().starts_with("PCI\\"))
                .and_then(query_pci_max_bar_mb)
                .map(|mb| classify_rebar_from_bar_mb(Some(mb)))
                .unwrap_or(None);

            GpuInfo {
                driver_version: format_nvidia_wddm_version(&gpu_name, &raw_ver),
                name: gpu_name,
                vram_gb: (g.vram_bytes.unwrap_or(0) as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0)
                    .round()
                    / 10.0,
                driver_date: g.driver_date.unwrap_or_default(),
                rebar_enabled,
                pcie_link_info: g.pcie_link_info,
            }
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

            let smart_available = d.wear_percent.is_some()
                || d.temperature_c.is_some()
                || d.power_on_hours.is_some()
                || d.read_errors.is_some()
                || d.write_errors.is_some();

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
                power_on_hours: d.power_on_hours,
                temp_max_c: d.temp_max_c,
                start_stop_count: d.start_stop_count,
                smart_available,
            }
        })
        .collect();

    // Monitors (pure Rust user32.dll FFI — fast startup without C# compilation)
    let monitors: Vec<MonitorInfo> = enumerate_monitors_native();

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

    let dvr_policy = read_registry_u32(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Policies\Microsoft\Windows\GameDVR",
        "AllowGameDVR",
    );
    let app_capture = read_registry_u32(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        "AppCaptureEnabled",
    );
    let hist_capture = read_registry_u32(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        "HistoricalCaptureEnabled",
    );

    let game_dvr_background_recording =
        is_gamedvr_background_recording_active(dvr_policy, app_capture, hist_capture);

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
        startup_app_count: count_enabled_startup_entries(),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_mod(locator: &str, bank: &str) -> RamModuleInfo {
        RamModuleInfo {
            manufacturer: "Kingston".to_string(),
            part_number: "KF432C16BB/8".to_string(),
            capacity_gb: 8.0,
            configured_speed_mhz: 3200,
            rated_speed_mhz: 3200,
            memory_type: "DDR4".to_string(),
            device_locator: locator.to_string(),
            bank_label: bank.to_string(),
            voltage_mv: Some(1350),
        }
    }

    #[test]
    fn ram_two_slots_dimm1_dimm1_is_always_dual_channel() {
        let mods = vec![
            mk_mod("DIMM 1", "P0 CHANNEL A"),
            mk_mod("DIMM 1", "P0 CHANNEL B"),
        ];
        // Both real 2-slot board and boards reporting 4 slots in SMBIOS
        assert_eq!(analyze_ram_channels(&mods, 2), ("Dual-Channel".to_string(), false));
        assert_eq!(analyze_ram_channels(&mods, 4), ("Dual-Channel".to_string(), false));

        // Even with generic P0/P1 banks, 2-slot board or identical locators never trigger wrong-slot
        let generic_mods = vec![mk_mod("DIMM 1", "BANK 0"), mk_mod("DIMM 1", "BANK 1")];
        assert_eq!(analyze_ram_channels(&generic_mods, 2), ("Dual-Channel".to_string(), false));
        assert_eq!(analyze_ram_channels(&generic_mods, 4), ("Dual-Channel".to_string(), false));
    }

    #[test]
    fn ram_four_slots_same_channel_a1_a2_flags_single_channel() {
        let mods = vec![mk_mod("DIMM_A1", "BANK 0"), mk_mod("DIMM_A2", "BANK 1")];
        assert_eq!(analyze_ram_channels(&mods, 4), ("Single-Channel".to_string(), true));
    }

    #[test]
    fn ram_four_slots_interleaved_a2_b2_is_dual_channel() {
        let mods = vec![mk_mod("DIMM_A2", "BANK 1"), mk_mod("DIMM_B2", "BANK 3")];
        assert_eq!(analyze_ram_channels(&mods, 4), ("Dual-Channel".to_string(), false));
    }

    #[test]
    fn gamedvr_windows11_defaults_and_off_state_are_not_flagged() {
        // Fresh Win 11 where AppCaptureEnabled / HistoricalCaptureEnabled do not exist
        assert!(!is_gamedvr_background_recording_active(None, None, None));
        // Explicitly turned off in Settings -> Gaming -> Captures
        assert!(!is_gamedvr_background_recording_active(None, Some(0), Some(0)));
        // Active via HistoricalCaptureEnabled ("Grabar lo que ha pasado" = On)
        assert!(is_gamedvr_background_recording_active(None, Some(0), Some(1)));
        assert!(is_gamedvr_background_recording_active(None, Some(1), None));
        // Blocked by group policy even if user reg keys were 1
        assert!(!is_gamedvr_background_recording_active(Some(0), Some(1), Some(1)));
    }

    #[test]
    fn intel_dual_controller_4slot_is_dual_channel_unless_same_mc() {
        // Controller0-ChannelA vs Controller1-ChannelA = Dual-Channel across controllers
        let dual_mc = vec![
            mk_mod("Controller0-ChannelA-DIMM1", "BANK 0"),
            mk_mod("Controller1-ChannelA-DIMM1", "BANK 2"),
        ];
        assert_eq!(analyze_ram_channels(&dual_mc, 4), ("Dual-Channel".to_string(), false));

        // Same controller + same channel = Single-Channel wrong slots
        let same_mc = vec![
            mk_mod("Controller0-ChannelA-DIMM0", "BANK 0"),
            mk_mod("Controller0-ChannelA-DIMM1", "BANK 1"),
        ];
        assert_eq!(analyze_ram_channels(&same_mc, 4), ("Single-Channel".to_string(), true));
    }

    #[test]
    fn native_2400_jedec_stick_is_not_flagged_as_missing_xmp() {
        let mut native_mod = mk_mod("Controller0-ChannelA-DIMM0", "BANK 0");
        native_mod.part_number = "PSD44G240081".to_string();
        native_mod.configured_speed_mhz = 2400;
        native_mod.rated_speed_mhz = 2400;
        assert!(!detect_suspected_no_xmp(
            ChassisType::Desktop,
            "DDR4",
            2400,
            2400,
            &[native_mod]
        ));

        let mut xmp_mod = mk_mod("DIMM_A2", "BANK 1");
        xmp_mod.part_number = "CMK16GX4M2B3200C16".to_string();
        xmp_mod.configured_speed_mhz = 2133;
        xmp_mod.rated_speed_mhz = 3200;
        assert!(detect_suspected_no_xmp(
            ChassisType::Desktop,
            "DDR4",
            2133,
            3200,
            &[xmp_mod]
        ));
    }

    #[test]
    fn nvidia_wddm_driver_version_converts_to_short_branch() {
        assert_eq!(
            format_nvidia_wddm_version("NVIDIA T400", "32.0.16.2114"),
            "621.14"
        );
        assert_eq!(
            format_nvidia_wddm_version("NVIDIA GeForce RTX 4070", "32.0.15.6614"),
            "566.14"
        );
        assert_eq!(
            format_nvidia_wddm_version("AMD Radeon RX 7800 XT", "31.0.24002.92"),
            "31.0.24002.92"
        );
    }

    #[test]
    fn rebar_bar_size_classifier_handles_256mb_off_and_16gb_large_bar_on() {
        assert_eq!(classify_rebar_from_bar_mb(Some(16384)), Some(true)); // RTX 3060 12GB ReBAR ON (ResType_MemLarge)
        assert_eq!(classify_rebar_from_bar_mb(Some(8192)), Some(true));  // 8GB GPU ReBAR ON
        assert_eq!(classify_rebar_from_bar_mb(Some(512)), Some(true));   // 4GB GPU small ReBAR ON
        assert_eq!(classify_rebar_from_bar_mb(Some(256)), Some(false));  // Legacy BAR1 = 256MB (ReBAR OFF)
        assert_eq!(classify_rebar_from_bar_mb(None), None);
    }

    #[test]
    fn win32_display_structs_match_abi_sizes() {
        assert_eq!(std::mem::size_of::<DisplayDeviceW>(), 840);
        assert_eq!(std::mem::size_of::<DevModeW>(), 220);
        let sample: [u16; 6] = ['D' as u16, 'E' as u16, 'L' as u16, 'L' as u16, 0, 'X' as u16];
        assert_eq!(wide_slice_to_string(&sample), "DELL");
    }
}

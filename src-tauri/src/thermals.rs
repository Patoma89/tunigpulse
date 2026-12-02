use crate::powershell::run_powershell;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::process::Command;
use sysinfo::Components;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThermalSensor {
    pub id: String,
    pub name: String,
    pub category: String,
    pub temp_c: f64,
    pub source: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuThermalDetails {
    pub vendor: String,
    pub name: String,
    pub temp_c: f64,
    pub hotspot_temp_c: Option<f64>,
    pub fan_percent: Option<u32>,
    pub power_w: Option<f64>,
    pub power_limit_w: Option<f64>,
    pub core_clock_mhz: Option<u32>,
    pub mem_clock_mhz: Option<u32>,
    pub gpu_util_percent: Option<u32>,
    pub vram_used_mb: Option<u32>,
    pub vram_total_mb: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThermalSnapshot {
    pub sampled_at: String,
    pub sensors: Vec<ThermalSensor>,
    pub gpu_details: Option<GpuThermalDetails>,
    pub has_direct_cpu_sensor: bool,
    pub lhm_detected: bool,
}

fn parse_opt_f64(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("[N/A]") || t.eq_ignore_ascii_case("N/A") {
        None
    } else {
        t.parse::<f64>().ok()
    }
}

fn parse_opt_u32(s: &str) -> Option<u32> {
    parse_opt_f64(s).map(|v| v.round().max(0.0) as u32)
}

fn poll_nvidia_gpu_details() -> Option<GpuThermalDetails> {
    let out = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,temperature.gpu,fan.speed,power.draw,power.limit,clocks.gr,clocks.mem,utilization.gpu,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;

    if !out.status.success() {
        return None;
    }

    let line = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()?
        .trim()
        .to_string();
    let p: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
    if p.len() < 10 {
        return None;
    }

    let temp_c = parse_opt_f64(p[1])?;
    Some(GpuThermalDetails {
        vendor: "NVIDIA".to_string(),
        name: p[0].to_string(),
        temp_c,
        hotspot_temp_c: None,
        fan_percent: parse_opt_u32(p[2]),
        power_w: parse_opt_f64(p[3]).map(|v| (v * 10.0).round() / 10.0),
        power_limit_w: parse_opt_f64(p[4]).map(|v| (v * 10.0).round() / 10.0),
        core_clock_mhz: parse_opt_u32(p[5]),
        mem_clock_mhz: parse_opt_u32(p[6]),
        gpu_util_percent: parse_opt_u32(p[7]),
        vram_used_mb: parse_opt_u32(p[8]),
        vram_total_mb: parse_opt_u32(p[9]),
    })
}

pub fn parse_adl_millidegrees_to_c(raw: i32) -> Option<f64> {
    if (10_000..=125_000).contains(&raw) {
        Some(((raw as f64 / 1000.0) * 10.0).round() / 10.0)
    } else if (10..=125).contains(&raw) {
        Some(raw as f64)
    } else {
        None
    }
}

pub fn poll_amd_adl_gpu_details() -> Option<GpuThermalDetails> {
    use std::ffi::{c_char, c_void, CStr, CString};
    use std::iter::once;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> *mut c_void;
        fn FreeLibrary(h_lib_module: *mut c_void) -> i32;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const c_char) -> *mut c_void;
        fn GetProcessHeap() -> *mut c_void;
        fn HeapAlloc(h_heap: *mut c_void, dw_flags: u32, dw_bytes: usize) -> *mut c_void;
    }

    extern "C" fn adl_alloc(size: i32) -> *mut c_void {
        if size <= 0 {
            return std::ptr::null_mut();
        }
        unsafe { HeapAlloc(GetProcessHeap(), 0x0000_0008, size as usize) }
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct AdlAdapterInfo {
        size: i32,
        adapter_index: i32,
        udid: [u8; 256],
        bus_number: i32,
        device_number: i32,
        function_number: i32,
        vendor_id: i32,
        adapter_name: [u8; 256],
        display_name: [u8; 256],
        present: i32,
        exist: i32,
        driver_path: [u8; 256],
        driver_path_ext: [u8; 256],
        pnp_string: [u8; 256],
        os_display_index: i32,
    }

    #[repr(C)]
    struct AdlTemperature {
        size: i32,
        temperature: i32,
    }

    #[repr(C)]
    struct AdlFanSpeedValue {
        size: i32,
        speed_type: i32,
        fan_speed: i32,
        flags: i32,
    }

    #[repr(C)]
    struct AdlPmActivity {
        size: i32,
        engine_clock: i32,
        memory_clock: i32,
        vddc: i32,
        activity_percent: i32,
        current_performance_level: i32,
        current_bus_speed: i32,
        current_bus_lanes: i32,
        maximum_bus_lanes: i32,
        reserved: i32,
    }

    #[repr(C)]
    struct AdlOdnPerformanceStatus {
        core_clock: i32,
        memory_clock: i32,
        dcef_clock: i32,
        gfx_clock: i32,
        uvd_clock: i32,
        vce_clock: i32,
        gpu_activity_percent: i32,
        cur_core_perf: i32,
        cur_mem_perf: i32,
        cur_dcef_perf: i32,
        cur_gfx_perf: i32,
        uvd_perf: i32,
        vce_perf: i32,
        bus_speed: i32,
        bus_lanes: i32,
        max_bus_lanes: i32,
        vddc: i32,
        vddci: i32,
    }

    type FnMainCreate =
        unsafe extern "C" fn(extern "C" fn(i32) -> *mut c_void, i32, *mut *mut c_void) -> i32;
    type FnMainDestroy = unsafe extern "C" fn(*mut c_void) -> i32;
    type FnNumAdapters = unsafe extern "C" fn(*mut c_void, *mut i32) -> i32;
    type FnAdapterInfo = unsafe extern "C" fn(*mut c_void, *mut AdlAdapterInfo, i32) -> i32;
    type FnAdapterActive = unsafe extern "C" fn(*mut c_void, i32, *mut i32) -> i32;
    type FnOdnTempGet = unsafe extern "C" fn(*mut c_void, i32, i32, *mut i32) -> i32;
    type FnOd5TempGet = unsafe extern "C" fn(*mut c_void, i32, i32, *mut AdlTemperature) -> i32;
    type FnOd5FanGet = unsafe extern "C" fn(*mut c_void, i32, i32, *mut AdlFanSpeedValue) -> i32;
    type FnOd5ActivityGet = unsafe extern "C" fn(*mut c_void, i32, *mut AdlPmActivity) -> i32;
    type FnOdnPerfStatusGet =
        unsafe extern "C" fn(*mut c_void, i32, *mut AdlOdnPerformanceStatus) -> i32;

    struct AdlGuard {
        lib: *mut c_void,
        ctx: *mut c_void,
        destroy: Option<FnMainDestroy>,
    }

    impl Drop for AdlGuard {
        fn drop(&mut self) {
            unsafe {
                if !self.ctx.is_null() {
                    if let Some(d) = self.destroy {
                        d(self.ctx);
                    }
                }
                if !self.lib.is_null() {
                    FreeLibrary(self.lib);
                }
            }
        }
    }

    unsafe fn proc_ptr(lib: *mut c_void, name: &str) -> Option<*mut c_void> {
        let cname = CString::new(name).ok()?;
        let ptr = GetProcAddress(lib, cname.as_ptr());
        if ptr.is_null() {
            None
        } else {
            Some(ptr)
        }
    }

    let dll_w: Vec<u16> = "atiadlxx.dll".encode_utf16().chain(once(0)).collect();
    let lib = unsafe { LoadLibraryW(dll_w.as_ptr()) };
    if lib.is_null() {
        return None;
    }

    let mut guard = AdlGuard {
        lib,
        ctx: std::ptr::null_mut(),
        destroy: None,
    };

    unsafe {
        let create: FnMainCreate =
            std::mem::transmute(proc_ptr(lib, "ADL2_Main_Control_Create")?);
        let destroy: FnMainDestroy =
            std::mem::transmute(proc_ptr(lib, "ADL2_Main_Control_Destroy")?);
        guard.destroy = Some(destroy);

        let mut ctx: *mut c_void = std::ptr::null_mut();
        if create(adl_alloc, 1, &mut ctx) != 0 || ctx.is_null() {
            return None;
        }
        guard.ctx = ctx;

        let num_adapters_fn: FnNumAdapters =
            std::mem::transmute(proc_ptr(lib, "ADL2_Adapter_NumberOfAdapters_Get")?);
        let info_fn: FnAdapterInfo =
            std::mem::transmute(proc_ptr(lib, "ADL2_Adapter_AdapterInfo_Get")?);
        let active_fn: Option<FnAdapterActive> =
            proc_ptr(lib, "ADL2_Adapter_Active_Get").map(|p| std::mem::transmute(p));

        let mut count: i32 = 0;
        if num_adapters_fn(ctx, &mut count) != 0 || count <= 0 || count > 64 {
            return None;
        }

        let mut infos: Vec<AdlAdapterInfo> = vec![std::mem::zeroed(); count as usize];
        let buf_size = (count as usize * std::mem::size_of::<AdlAdapterInfo>()) as i32;
        if info_fn(ctx, infos.as_mut_ptr(), buf_size) != 0 {
            return None;
        }

        let odn_temp: Option<FnOdnTempGet> =
            proc_ptr(lib, "ADL2_OverdriveN_Temperature_Get").map(|p| std::mem::transmute(p));
        let od5_temp: Option<FnOd5TempGet> =
            proc_ptr(lib, "ADL2_Overdrive5_Temperature_Get").map(|p| std::mem::transmute(p));
        let od5_fan: Option<FnOd5FanGet> =
            proc_ptr(lib, "ADL2_Overdrive5_FanSpeed_Get").map(|p| std::mem::transmute(p));
        let od5_act: Option<FnOd5ActivityGet> =
            proc_ptr(lib, "ADL2_Overdrive5_CurrentActivity_Get").map(|p| std::mem::transmute(p));
        let odn_perf: Option<FnOdnPerfStatusGet> =
            proc_ptr(lib, "ADL2_OverdriveN_PerformanceStatus_Get").map(|p| std::mem::transmute(p));

        for info in &infos {
            if (info.vendor_id != 0 && info.vendor_id != 0x1002) || info.present == 0 {
                continue;
            }
            if let Some(afn) = active_fn {
                let mut status: i32 = 0;
                if afn(ctx, info.adapter_index, &mut status) != 0 || status == 0 {
                    continue;
                }
            }

            let mut temp_c: Option<f64> = None;
            let mut hotspot_temp_c: Option<f64> = None;
            if let Some(f) = odn_temp {
                let mut raw: i32 = 0;
                if f(ctx, info.adapter_index, 1, &mut raw) == 0 {
                    temp_c = parse_adl_millidegrees_to_c(raw);
                }
                let mut hot_raw: i32 = 0;
                if f(ctx, info.adapter_index, 7, &mut hot_raw) == 0 {
                    hotspot_temp_c = parse_adl_millidegrees_to_c(hot_raw);
                }
            }
            if temp_c.is_none() {
                if let Some(f) = od5_temp {
                    let mut t = AdlTemperature {
                        size: std::mem::size_of::<AdlTemperature>() as i32,
                        temperature: 0,
                    };
                    if f(ctx, info.adapter_index, 0, &mut t) == 0 {
                        temp_c = parse_adl_millidegrees_to_c(t.temperature);
                    }
                }
            }

            let Some(edge_temp) = temp_c else {
                continue;
            };

            let mut fan_percent: Option<u32> = None;
            if let Some(f) = od5_fan {
                let mut fv = AdlFanSpeedValue {
                    size: std::mem::size_of::<AdlFanSpeedValue>() as i32,
                    speed_type: 1,
                    fan_speed: 0,
                    flags: 0,
                };
                if f(ctx, info.adapter_index, 0, &mut fv) == 0 && (0..=100).contains(&fv.fan_speed) {
                    fan_percent = Some(fv.fan_speed as u32);
                }
            }

            let mut core_clock_mhz: Option<u32> = None;
            let mut mem_clock_mhz: Option<u32> = None;
            let mut gpu_util_percent: Option<u32> = None;

            if let Some(f) = odn_perf {
                let mut ps: AdlOdnPerformanceStatus = std::mem::zeroed();
                if f(ctx, info.adapter_index, &mut ps) == 0 {
                    if ps.core_clock > 0 {
                        core_clock_mhz = Some((ps.core_clock / 100) as u32);
                    }
                    if ps.memory_clock > 0 {
                        mem_clock_mhz = Some((ps.memory_clock / 100) as u32);
                    }
                    if (0..=100).contains(&ps.gpu_activity_percent) {
                        gpu_util_percent = Some(ps.gpu_activity_percent as u32);
                    }
                }
            }
            if core_clock_mhz.is_none() || gpu_util_percent.is_none() {
                if let Some(f) = od5_act {
                    let mut act: AdlPmActivity = std::mem::zeroed();
                    act.size = std::mem::size_of::<AdlPmActivity>() as i32;
                    if f(ctx, info.adapter_index, &mut act) == 0 {
                        if core_clock_mhz.is_none() && act.engine_clock > 0 {
                            core_clock_mhz = Some((act.engine_clock / 100) as u32);
                        }
                        if mem_clock_mhz.is_none() && act.memory_clock > 0 {
                            mem_clock_mhz = Some((act.memory_clock / 100) as u32);
                        }
                        if gpu_util_percent.is_none() && (0..=100).contains(&act.activity_percent) {
                            gpu_util_percent = Some(act.activity_percent as u32);
                        }
                    }
                }
            }

            let raw_name = CStr::from_ptr(info.adapter_name.as_ptr() as *const c_char)
                .to_string_lossy()
                .trim()
                .to_string();

            return Some(GpuThermalDetails {
                vendor: "AMD".to_string(),
                name: if raw_name.is_empty() {
                    "AMD Radeon GPU".to_string()
                } else {
                    raw_name
                },
                temp_c: edge_temp,
                hotspot_temp_c,
                fan_percent,
                power_w: None,
                power_limit_w: None,
                core_clock_mhz,
                mem_clock_mhz,
                gpu_util_percent,
                vram_used_mb: None,
                vram_total_mb: None,
            });
        }
    }

    None
}

pub fn poll_gpu_quick() -> Option<GpuThermalDetails> {
    poll_nvidia_gpu_details().or_else(poll_amd_adl_gpu_details)
}

/// Fast (<2ms, zero PowerShell) thermal poll for the background system tray watchdog:
/// collects GPU (NVML/ADL), CPU (Shared Memory bridges), and Storage (native IOCTL SMART).
pub fn poll_watchdog_temps() -> Vec<ThermalSensor> {
    let mut sensors = Vec::new();
    let mut seen = HashSet::new();

    if let Some(gpu) = poll_gpu_quick() {
        let is_amd = gpu.vendor.eq_ignore_ascii_case("AMD");
        seen.insert(format!("gpu|{}", gpu.name.to_lowercase()));
        sensors.push(ThermalSensor {
            id: if is_amd { "gpu_amd_core" } else { "gpu_nvidia_core" }.to_string(),
            name: gpu.name.clone(),
            category: "GPU".to_string(),
            temp_c: gpu.temp_c,
            source: if is_amd { "AMD ADL" } else { "NVIDIA NVML" }.to_string(),
            detail: gpu.fan_percent.map(|f| format!("Ventilador {}%", f)),
        });
        if let Some(hotspot) = gpu.hotspot_temp_c {
            sensors.push(ThermalSensor {
                id: "gpu_amd_hotspot".to_string(),
                name: format!("{} (Hotspot)", gpu.name),
                category: "GPU".to_string(),
                temp_c: hotspot,
                source: "AMD ADL".to_string(),
                detail: Some("Sensor Junction / Hotspot".to_string()),
            });
        }
    }

    let (shm_sensors, _) = win_storage_shm::poll_shared_memory_sensors();
    for s in shm_sensors {
        if s.category == "CPU" && seen.insert(format!("cpu|{}", s.name.to_lowercase())) {
            sensors.push(s);
        }
    }

    let native_disks = win_storage_shm::poll_native_storage_temps();
    sensors.extend(build_disk_thermal_sensors(&native_disks));

    sensors
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsThermalProbe {
    lhm_detected: Option<bool>,
    lhm_sensors: Option<Vec<PsLhmSensor>>,
    disks: Option<Vec<PsDiskTemp>>,
    acpi_zones: Option<Vec<PsAcpiZone>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsLhmSensor {
    name: Option<String>,
    parent: Option<String>,
    value: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsDiskTemp {
    device_id: Option<String>,
    model: Option<String>,
    bus_type: Option<String>,
    temperature_c: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PsAcpiZone {
    instance_name: Option<String>,
    temp_c: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct DiskEntry {
    pub device_id: String,
    pub model: String,
    pub bus_type: String,
    pub temp_c: f64,
    pub source: String,
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn read_cstr(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

pub fn parse_storage_temp_descriptor(buf: &[u8]) -> Option<f64> {
    if buf.len() < 40 {
        return None;
    }
    let info_count = u16::from_le_bytes([buf[12], buf[13]]) as usize;
    for i in 0..info_count.min(16) {
        let off = 24 + i * 16;
        if off + 16 > buf.len() {
            break;
        }
        let raw_c = i16::from_le_bytes([buf[off + 2], buf[off + 3]]) as f64;
        if (5.0..=115.0).contains(&raw_c) {
            return Some(round1(raw_c));
        }
    }
    None
}

pub fn parse_nvme_health_log_temp_c(buf: &[u8]) -> Option<f64> {
    if buf.len() < 52 {
        return None;
    }
    let kelvin = u16::from_le_bytes([buf[49], buf[50]]);
    if !(278..=388).contains(&kelvin) {
        return None;
    }
    let c = round1(f64::from(kelvin) - 273.15);
    if (5.0..=115.0).contains(&c) {
        Some(c)
    } else {
        None
    }
}

pub fn build_disk_thermal_sensors(disks: &[DiskEntry]) -> Vec<ThermalSensor> {
    let mut model_counts: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    for d in disks {
        *model_counts.entry(d.model.to_lowercase()).or_insert(0) += 1;
    }

    disks
        .iter()
        .map(|d| {
            let dup = model_counts
                .get(&d.model.to_lowercase())
                .copied()
                .unwrap_or(0)
                > 1;
            let name = if dup {
                format!("{} (Disco #{})", d.model, d.device_id)
            } else {
                d.model.clone()
            };
            ThermalSensor {
                id: format!("disk_{}", d.device_id),
                name,
                category: "Almacenamiento".to_string(),
                temp_c: round1(d.temp_c),
                source: d.source.clone(),
                detail: Some(format!("{} · Disco #{}", d.bus_type, d.device_id)),
            }
        })
        .collect()
}

fn clean_acpi_zone_name(inst: &str, idx: usize) -> String {
    let t = inst.trim();
    if t.is_empty() {
        return format!("Zona Térmica ACPI #{}", idx + 1);
    }
    let upper = t.to_uppercase();
    if let Some(rest) = upper
        .strip_prefix("ACPI\\THERMALZONE\\")
        .or_else(|| upper.strip_prefix("\\_TZ."))
    {
        let short = rest.trim_end_matches("_0").trim();
        if !short.is_empty() {
            return format!("Zona Térmica ACPI ({})", short);
        }
    }
    if upper.contains("TZ") {
        format!("Zona Térmica ACPI #{}", idx + 1)
    } else {
        t.to_string()
    }
}

fn parse_hwinfo_shared_mem(bytes: &[u8]) -> Vec<ThermalSensor> {
    if bytes.len() < 44 {
        return Vec::new();
    }
    let sig = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if sig != 0x5369_5748 {
        return Vec::new();
    }

    let sensor_off = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]) as usize;
    let sensor_sz = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]) as usize;
    let sensor_cnt = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]) as usize;
    let reading_off = u32::from_le_bytes([bytes[32], bytes[33], bytes[34], bytes[35]]) as usize;
    let reading_sz = u32::from_le_bytes([bytes[36], bytes[37], bytes[38], bytes[39]]) as usize;
    let reading_cnt = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]) as usize;

    if sensor_sz < 264 || sensor_cnt > 2048 || reading_sz < 316 || reading_cnt > 16_384 {
        return Vec::new();
    }
    let Some(sensor_end) = sensor_sz
        .checked_mul(sensor_cnt)
        .and_then(|n| sensor_off.checked_add(n))
    else {
        return Vec::new();
    };
    let Some(reading_end) = reading_sz
        .checked_mul(reading_cnt)
        .and_then(|n| reading_off.checked_add(n))
    else {
        return Vec::new();
    };
    if sensor_end > bytes.len() || reading_end > bytes.len() {
        return Vec::new();
    }

    let mut parent_names: Vec<String> = Vec::with_capacity(sensor_cnt);
    for i in 0..sensor_cnt {
        let base = sensor_off + i * sensor_sz;
        let user = read_cstr(&bytes[base + 136..base + 264]);
        let orig = read_cstr(&bytes[base + 8..base + 136]);
        parent_names.push(if !user.is_empty() { user } else { orig });
    }

    let mut cpu_out = Vec::new();
    let mut gpu_extra = Vec::new();
    let mut seen = HashSet::new();

    for i in 0..reading_cnt {
        let base = reading_off + i * reading_sz;
        let r_type = u32::from_le_bytes([bytes[base], bytes[base + 1], bytes[base + 2], bytes[base + 3]]);
        if r_type != 1 {
            continue;
        }
        let val = f64::from_le_bytes([
            bytes[base + 284],
            bytes[base + 285],
            bytes[base + 286],
            bytes[base + 287],
            bytes[base + 288],
            bytes[base + 289],
            bytes[base + 290],
            bytes[base + 291],
        ]);
        if !val.is_finite() || !(10.0..=125.0).contains(&val) {
            continue;
        }

        let s_idx = u32::from_le_bytes([
            bytes[base + 4],
            bytes[base + 5],
            bytes[base + 6],
            bytes[base + 7],
        ]) as usize;
        let orig_label = read_cstr(&bytes[base + 12..base + 140]);
        let user_label = read_cstr(&bytes[base + 140..base + 268]);
        let label = if !user_label.is_empty() {
            user_label
        } else {
            orig_label
        };
        if label.is_empty() {
            continue;
        }

        let parent = parent_names.get(s_idx).map(String::as_str).unwrap_or("");
        let ll = label.to_lowercase();
        let pl = parent.to_lowercase();

        let is_primary_cpu = (pl.contains("cpu")
            || ll.contains("tctl")
            || ll.contains("tdie")
            || ll.contains("cpu package"))
            && (ll.contains("tctl")
                || ll.contains("tdie")
                || ll.contains("cpu package")
                || ll.contains("cpu die")
                || ll.contains("core temperatures")
                || ll.contains("core max")
                || ll.contains("ccd1"));

        if is_primary_cpu && cpu_out.len() < 2 && seen.insert(ll.clone()) {
            cpu_out.push(ThermalSensor {
                id: format!("hwinfo_cpu_{}", i),
                name: label,
                category: "CPU".to_string(),
                temp_c: round1(val),
                source: "HWiNFO64".to_string(),
                detail: if parent.is_empty() {
                    None
                } else {
                    Some(parent.to_string())
                },
            });
            continue;
        }

        let is_gpu_extra = pl.contains("gpu")
            && (ll.contains("hot spot") || ll.contains("hotspot") || ll.contains("memory junction"));
        if is_gpu_extra && gpu_extra.len() < 2 && seen.insert(ll) {
            gpu_extra.push(ThermalSensor {
                id: format!("hwinfo_gpu_{}", i),
                name: label,
                category: "GPU".to_string(),
                temp_c: round1(val),
                source: "HWiNFO64".to_string(),
                detail: if parent.is_empty() {
                    None
                } else {
                    Some(parent.to_string())
                },
            });
        }
    }

    cpu_out.extend(gpu_extra);
    cpu_out
}

fn parse_afterburner_shared_mem(bytes: &[u8]) -> Vec<ThermalSensor> {
    if bytes.len() < 24 {
        return Vec::new();
    }
    let sig_u32 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if &bytes[0..4] != b"MAHM" && sig_u32 != 0x4D41_484D {
        return Vec::new();
    }

    let header_sz = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let entry_cnt = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    let entry_sz = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) as usize;

    if header_sz < 24 || entry_cnt > 1024 || entry_sz < 1316 {
        return Vec::new();
    }
    let Some(end) = entry_sz
        .checked_mul(entry_cnt)
        .and_then(|n| header_sz.checked_add(n))
    else {
        return Vec::new();
    };
    if end > bytes.len() {
        return Vec::new();
    }

    let mut aggregate_cpu: Option<(String, f64)> = None;
    let mut max_core_cpu: Option<f64> = None;

    for i in 0..entry_cnt {
        let base = header_sz + i * entry_sz;
        let name = read_cstr(&bytes[base..base + 260]);
        let units = read_cstr(&bytes[base + 260..base + 520]);
        let local_name = read_cstr(&bytes[base + 520..base + 780]);
        let local_units = read_cstr(&bytes[base + 780..base + 1040]);

        let unit_check = format!("{} {}", units, local_units).to_uppercase();
        if !unit_check.contains('C') {
            continue;
        }

        let val = f32::from_le_bytes([
            bytes[base + 1300],
            bytes[base + 1301],
            bytes[base + 1302],
            bytes[base + 1303],
        ]) as f64;
        if !val.is_finite() || !(10.0..=125.0).contains(&val) {
            continue;
        }

        let nl = name.to_lowercase();
        let lnl = local_name.to_lowercase();
        if nl == "cpu temperature" || nl.contains("cpu package") || lnl == "cpu temperature" {
            aggregate_cpu = Some((if !local_name.is_empty() { local_name } else { name }, round1(val)));
            break;
        }
        if nl.starts_with("cpu") && nl.contains("temperature") {
            max_core_cpu = Some(max_core_cpu.map_or(val, |m| m.max(val)));
        }
    }

    if let Some((label, temp)) = aggregate_cpu {
        return vec![ThermalSensor {
            id: "ab_cpu_pkg".to_string(),
            name: label,
            category: "CPU".to_string(),
            temp_c: temp,
            source: "MSI Afterburner".to_string(),
            detail: Some("Shared Memory MAHM".to_string()),
        }];
    }
    if let Some(temp) = max_core_cpu {
        return vec![ThermalSensor {
            id: "ab_cpu_max".to_string(),
            name: "CPU (Pico núcleos)".to_string(),
            category: "CPU".to_string(),
            temp_c: round1(temp),
            source: "MSI Afterburner".to_string(),
            detail: Some("Shared Memory MAHM".to_string()),
        }];
    }
    Vec::new()
}

fn parse_core_temp_shared_mem(bytes: &[u8]) -> Vec<ThermalSensor> {
    if bytes.len() < 2686 {
        return Vec::new();
    }
    let tj_max = u32::from_le_bytes([bytes[1024], bytes[1025], bytes[1026], bytes[1027]]) as f64;
    let core_cnt = u32::from_le_bytes([bytes[1536], bytes[1537], bytes[1538], bytes[1539]]) as usize;
    let cpu_cnt = u32::from_le_bytes([bytes[1540], bytes[1541], bytes[1542], bytes[1543]]) as usize;
    if !(1..=256).contains(&core_cnt) || !(1..=16).contains(&cpu_cnt) {
        return Vec::new();
    }

    let cpu_name = read_cstr(&bytes[2584..2684]);
    let is_f = bytes[2684] != 0;
    let is_delta = bytes[2685] != 0;

    let mut max_temp: Option<f64> = None;
    for i in 0..core_cnt {
        let off = 1544 + i * 4;
        if off + 4 > 2568 {
            break;
        }
        let raw = f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]) as f64;
        if !raw.is_finite() {
            continue;
        }
        let mut c = if is_delta && tj_max >= 50.0 {
            tj_max - raw
        } else {
            raw
        };
        if is_f {
            c = (c - 32.0) * 5.0 / 9.0;
        }
        if (10.0..=125.0).contains(&c) {
            max_temp = Some(max_temp.map_or(c, |m| m.max(c)));
        }
    }

    if let Some(t) = max_temp {
        vec![ThermalSensor {
            id: "coretemp_cpu".to_string(),
            name: if cpu_name.is_empty() {
                "CPU Package / Núcleo".to_string()
            } else {
                cpu_name
            },
            category: "CPU".to_string(),
            temp_c: round1(t),
            source: "Core Temp".to_string(),
            detail: Some(format!("Pico entre {} núcleos", core_cnt)),
        }]
    } else {
        Vec::new()
    }
}

#[cfg(windows)]
mod win_storage_shm {
    use super::{
        parse_afterburner_shared_mem, parse_core_temp_shared_mem, parse_hwinfo_shared_mem,
        parse_nvme_health_log_temp_c, parse_storage_temp_descriptor, read_cstr, DiskEntry,
        ThermalSensor,
    };
    use std::ffi::c_void;
    use std::iter::once;
    use std::ptr::{null, null_mut};

    const FILE_SHARE_READ_WRITE: u32 = 0x3;
    const OPEN_EXISTING: u32 = 3;
    const GENERIC_READ_WRITE: u32 = 0xC000_0000;
    const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
    const FILE_MAP_READ: u32 = 0x0004;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const INVALID_HANDLE: *mut c_void = (-1isize) as *mut c_void;

    #[repr(C)]
    struct MemoryBasicInformation {
        base_address: *mut c_void,
        allocation_base: *mut c_void,
        allocation_protect: u32,
        #[cfg(target_pointer_width = "64")]
        partition_id: u16,
        region_size: usize,
        state: u32,
        protect: u32,
        type_: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(
            lp_file_name: *const u16,
            dw_desired_access: u32,
            dw_share_mode: u32,
            lp_security_attributes: *const c_void,
            dw_creation_disposition: u32,
            dw_flags_and_attributes: u32,
            h_template_file: *mut c_void,
        ) -> *mut c_void;
        fn DeviceIoControl(
            h_device: *mut c_void,
            dw_io_control_code: u32,
            lp_in_buffer: *const c_void,
            n_in_buffer_size: u32,
            lp_out_buffer: *mut c_void,
            n_out_buffer_size: u32,
            lp_bytes_returned: *mut u32,
            lp_overlapped: *mut c_void,
        ) -> i32;
        fn CloseHandle(h_object: *mut c_void) -> i32;
        fn OpenFileMappingW(
            dw_desired_access: u32,
            b_inherit_handle: i32,
            lp_name: *const u16,
        ) -> *mut c_void;
        fn MapViewOfFile(
            h_file_mapping_object: *mut c_void,
            dw_desired_access: u32,
            dw_file_offset_high: u32,
            dw_file_offset_low: u32,
            dw_number_of_bytes_to_map: usize,
        ) -> *const c_void;
        fn UnmapViewOfFile(lp_base_address: *const c_void) -> i32;
        fn OpenMutexW(
            dw_desired_access: u32,
            b_inherit_handle: i32,
            lp_name: *const u16,
        ) -> *mut c_void;
        fn WaitForSingleObject(h_handle: *mut c_void, dw_milliseconds: u32) -> u32;
        fn ReleaseMutex(h_mutex: *mut c_void) -> i32;
        fn VirtualQuery(
            lp_address: *const c_void,
            lp_buffer: *mut MemoryBasicInformation,
            dw_length: usize,
        ) -> usize;
    }

    struct HandleGuard(*mut c_void);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    struct MapViewGuard(*const c_void);
    impl Drop for MapViewGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    UnmapViewOfFile(self.0);
                }
            }
        }
    }

    struct MutexLockGuard(*mut c_void, bool);
    impl Drop for MutexLockGuard {
        fn drop(&mut self) {
            unsafe {
                if self.1 && !self.0.is_null() {
                    ReleaseMutex(self.0);
                }
                if !self.0.is_null() {
                    CloseHandle(self.0);
                }
            }
        }
    }

    fn open_drive_handle(drive_idx: u32, access: u32) -> Option<HandleGuard> {
        let wide: Vec<u16> = format!("\\\\.\\PhysicalDrive{}", drive_idx)
            .encode_utf16()
            .chain(once(0))
            .collect();
        let h = unsafe {
            CreateFileW(
                wide.as_ptr(),
                access,
                FILE_SHARE_READ_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        if h.is_null() || h == INVALID_HANDLE {
            None
        } else {
            Some(HandleGuard(h))
        }
    }

    fn query_storage_temp_51(handle: *mut c_void) -> Option<f64> {
        let query = [51u32, 0u32, 0u32];
        let mut out = [0u8; 512];
        let mut ret: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_STORAGE_QUERY_PROPERTY,
                query.as_ptr().cast(),
                std::mem::size_of_val(&query) as u32,
                out.as_mut_ptr().cast(),
                out.len() as u32,
                &mut ret,
                null_mut(),
            )
        };
        if ok != 0 {
            parse_storage_temp_descriptor(&out[..(ret as usize).min(out.len())])
        } else {
            None
        }
    }

    fn query_nvme_health_49(handle: *mut c_void) -> Option<f64> {
        let mut buf = [0u8; 48 + 512];
        buf[0..4].copy_from_slice(&49u32.to_le_bytes());
        buf[4..8].copy_from_slice(&0u32.to_le_bytes());
        buf[8..12].copy_from_slice(&3u32.to_le_bytes());
        buf[12..16].copy_from_slice(&2u32.to_le_bytes());
        buf[16..20].copy_from_slice(&2u32.to_le_bytes());
        buf[20..24].copy_from_slice(&0u32.to_le_bytes());
        buf[24..28].copy_from_slice(&40u32.to_le_bytes());
        buf[28..32].copy_from_slice(&512u32.to_le_bytes());

        let mut ret: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_STORAGE_QUERY_PROPERTY,
                buf.as_ptr().cast(),
                buf.len() as u32,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut ret,
                null_mut(),
            )
        };
        if ok != 0 {
            parse_nvme_health_log_temp_c(&buf[..(ret as usize).min(buf.len())])
        } else {
            None
        }
    }

    pub fn poll_native_storage_temps() -> Vec<DiskEntry> {
        let mut out = Vec::new();
        for idx in 0..16u32 {
            let Some(h0) = open_drive_handle(idx, 0) else {
                continue;
            };

            let q_desc = [0u32, 0u32, 0u32];
            let mut desc_buf = [0u8; 1024];
            let mut ret: u32 = 0;
            let ok = unsafe {
                DeviceIoControl(
                    h0.0,
                    IOCTL_STORAGE_QUERY_PROPERTY,
                    q_desc.as_ptr().cast(),
                    std::mem::size_of_val(&q_desc) as u32,
                    desc_buf.as_mut_ptr().cast(),
                    desc_buf.len() as u32,
                    &mut ret,
                    null_mut(),
                )
            };
            let ret_len = (ret as usize).min(desc_buf.len());
            if ok == 0 || ret_len < 32 {
                continue;
            }

            let v_off =
                u32::from_le_bytes([desc_buf[12], desc_buf[13], desc_buf[14], desc_buf[15]])
                    as usize;
            let p_off =
                u32::from_le_bytes([desc_buf[16], desc_buf[17], desc_buf[18], desc_buf[19]])
                    as usize;
            let bus_code =
                u32::from_le_bytes([desc_buf[28], desc_buf[29], desc_buf[30], desc_buf[31]]);

            let vendor = if v_off > 0 && v_off < ret_len {
                read_cstr(&desc_buf[v_off..ret_len])
            } else {
                String::new()
            };
            let product = if p_off > 0 && p_off < ret_len {
                read_cstr(&desc_buf[p_off..ret_len])
            } else {
                String::new()
            };

            let model = match (vendor.is_empty(), product.is_empty()) {
                (false, false) => {
                    if product.to_lowercase().contains(&vendor.to_lowercase()) {
                        product
                    } else {
                        format!("{} {}", vendor, product)
                    }
                }
                (true, false) => product,
                (false, true) => vendor,
                (true, true) => format!("Disco #{}", idx),
            };

            let bus_type = match bus_code {
                17 => "NVMe",
                11 => "SATA",
                8 => "RAID",
                10 => "SAS",
                1 => "SCSI",
                7 => "USB",
                _ => "Almacenamiento",
            };

            let mut temp = query_storage_temp_51(h0.0);
            let rw_guard = if temp.is_none() {
                open_drive_handle(idx, GENERIC_READ_WRITE)
            } else {
                None
            };
            if temp.is_none() {
                if let Some(ref hrw) = rw_guard {
                    temp = query_storage_temp_51(hrw.0);
                }
            }
            if temp.is_none() && (bus_code == 17 || bus_code == 8) {
                temp = query_nvme_health_49(h0.0).or_else(|| {
                    rw_guard
                        .as_ref()
                        .and_then(|hrw| query_nvme_health_49(hrw.0))
                });
            }

            if let Some(temp_c) = temp {
                out.push(DiskEntry {
                    device_id: idx.to_string(),
                    model,
                    bus_type: bus_type.to_string(),
                    temp_c,
                    source: "SMART Nativo".to_string(),
                });
            }
        }
        out
    }

    fn read_shared_mem_bytes(name: &str, mutex_name: Option<&str>) -> Option<Vec<u8>> {
        let wide_map: Vec<u16> = name.encode_utf16().chain(once(0)).collect();
        let h_map = unsafe { OpenFileMappingW(FILE_MAP_READ, 0, wide_map.as_ptr()) };
        if h_map.is_null() {
            return None;
        }
        let _map_guard = HandleGuard(h_map);

        let ptr = unsafe { MapViewOfFile(h_map, FILE_MAP_READ, 0, 0, 0) };
        if ptr.is_null() {
            return None;
        }
        let _view_guard = MapViewGuard(ptr);

        let mut mbi: MemoryBasicInformation = unsafe { std::mem::zeroed() };
        let q = unsafe {
            VirtualQuery(
                ptr,
                &mut mbi,
                std::mem::size_of::<MemoryBasicInformation>(),
            )
        };
        if q == 0 || mbi.region_size == 0 {
            return None;
        }

        let _mtx_guard = mutex_name.and_then(|mn| {
            let wm: Vec<u16> = mn.encode_utf16().chain(once(0)).collect();
            let hm = unsafe { OpenMutexW(SYNCHRONIZE, 0, wm.as_ptr()) };
            if hm.is_null() {
                None
            } else {
                let wait = unsafe { WaitForSingleObject(hm, 80) };
                Some(MutexLockGuard(hm, wait == 0))
            }
        });

        let cap = mbi.region_size.min(4 * 1024 * 1024);
        let slice = unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), cap) };
        Some(slice.to_vec())
    }

    pub fn poll_shared_memory_sensors() -> (Vec<ThermalSensor>, bool) {
        let mut sensors = Vec::new();
        let mut detected = false;

        // 1. HWiNFO64 Shared Memory v2
        if let Some(bytes) = read_shared_mem_bytes("Global\\HWiNFO_SENS_SM2", Some("Global\\HWiNFO_SM2_MUTEX"))
            .or_else(|| read_shared_mem_bytes("HWiNFO_SENS_SM2", Some("HWiNFO_SM2_MUTEX")))
        {
            let hw = parse_hwinfo_shared_mem(&bytes);
            if !hw.is_empty() {
                detected = true;
                sensors.extend(hw);
            }
        }

        // 2. MSI Afterburner Shared Memory (MAHM)
        if let Some(bytes) = read_shared_mem_bytes("MAHMSharedMemory", None) {
            let ab = parse_afterburner_shared_mem(&bytes);
            if !ab.is_empty() {
                detected = true;
                sensors.extend(ab);
            }
        }

        // 3. Core Temp Shared Memory
        if let Some(bytes) = read_shared_mem_bytes("CoreTempMappingObjectEx", None)
            .or_else(|| read_shared_mem_bytes("CoreTempMappingObject", None))
        {
            let ct = parse_core_temp_shared_mem(&bytes);
            if !ct.is_empty() {
                detected = true;
                sensors.extend(ct);
            }
        }

        (sensors, detected)
    }
}

#[cfg(not(windows))]
mod win_storage_shm {
    use super::{DiskEntry, ThermalSensor};

    pub fn poll_native_storage_temps() -> Vec<DiskEntry> {
        Vec::new()
    }

    pub fn poll_shared_memory_sensors() -> (Vec<ThermalSensor>, bool) {
        (Vec::new(), false)
    }
}

pub fn read_thermal_snapshot(include_wmi_smart: bool) -> ThermalSnapshot {
    let mut sensors: Vec<ThermalSensor> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();
    let mut has_direct_cpu_sensor = false;
    let mut lhm_detected = false;

    let gpu_details = poll_gpu_quick();
    if let Some(gpu) = &gpu_details {
        seen_names.insert(gpu.name.to_lowercase());
        let is_amd = gpu.vendor.eq_ignore_ascii_case("AMD");
        sensors.push(ThermalSensor {
            id: if is_amd { "gpu_amd_core" } else { "gpu_nvidia_core" }.to_string(),
            name: gpu.name.clone(),
            category: "GPU".to_string(),
            temp_c: gpu.temp_c,
            source: if is_amd { "AMD ADL" } else { "NVIDIA NVML" }.to_string(),
            detail: gpu.fan_percent.map(|f| format!("Ventilador {}%", f)),
        });
        if let Some(hotspot) = gpu.hotspot_temp_c {
            sensors.push(ThermalSensor {
                id: "gpu_amd_hotspot".to_string(),
                name: format!("{} (Hotspot)", gpu.name),
                category: "GPU".to_string(),
                temp_c: hotspot,
                source: "AMD ADL".to_string(),
                detail: Some("Sensor Junction / Hotspot".to_string()),
            });
        }
    }

    // Native Shared Memory (HWiNFO64 / MSI Afterburner / Core Temp) — zero drivers, <1ms
    let (shm_sensors, shm_detected) = win_storage_shm::poll_shared_memory_sensors();
    if shm_detected {
        lhm_detected = true;
        for s in shm_sensors {
            if s.category == "CPU" {
                has_direct_cpu_sensor = true;
            }
            if seen_names.insert(format!("{}|{}", s.category, s.name.to_lowercase())) {
                sensors.push(s);
            }
        }
    }

    // Native Win32 Storage Temperature (PhysicalDrive0..15, IOCTL 51 + NVMe Health Log 49)
    let mut disk_entries: Vec<DiskEntry> = win_storage_shm::poll_native_storage_temps();
    let mut seen_disk_ids: HashSet<String> =
        disk_entries.iter().map(|d| d.device_id.clone()).collect();

    if include_wmi_smart {
        let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$lhmSensors = @()
$lhmDetected = $false

foreach ($ns in @('root\LibreHardwareMonitor', 'root\OpenHardwareMonitor')) {
    $items = @(Get-CimInstance -Namespace $ns -ClassName Sensor -Filter "SensorType='Temperature'" -ErrorAction SilentlyContinue)
    if ($items -and $items.Count -gt 0) {
        $lhmDetected = $true
        foreach ($it in $items) {
            if ($null -ne $it.Value -and $it.Value -gt 10 -and $it.Value -le 125) {
                $lhmSensors += [PSCustomObject]@{
                    name = "$($it.Name)"
                    parent = "$($it.Parent)"
                    value = [math]::Round([double]$it.Value, 1)
                }
            }
        }
        break
    }
}

$diskTemps = @(Get-PhysicalDisk | ForEach-Object {
    $rel = $_ | Get-StorageReliabilityCounter -ErrorAction SilentlyContinue
    if ($rel -and $null -ne $rel.Temperature -and $rel.Temperature -gt 0 -and $rel.Temperature -le 115) {
        [PSCustomObject]@{
            deviceId = "$($_.DeviceId)"
            model = "$($_.FriendlyName)".Trim()
            busType = "$($_.BusType)"
            temperatureC = [double]$rel.Temperature
        }
    }
})

$acpiZones = @(Get-CimInstance -Namespace root\WMI -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction SilentlyContinue | ForEach-Object {
    if ($_.CurrentTemperature) {
        $c = [math]::Round(([double]$_.CurrentTemperature / 10.0) - 273.15, 1)
        if ($c -ge 10.0 -and $c -le 125.0) {
            [PSCustomObject]@{
                instanceName = "$($_.InstanceName)"
                tempC = $c
            }
        }
    }
})

if ($acpiZones.Count -eq 0) {
    $acpiZones = @(Get-CimInstance -ClassName Win32_PerfFormattedData_Counters_ThermalZoneInformation -ErrorAction SilentlyContinue | ForEach-Object {
        $c = $null
        if ($_.HighPrecisionTemperature -and $_.HighPrecisionTemperature -gt 0) {
            $c = [math]::Round(([double]$_.HighPrecisionTemperature / 10.0) - 273.15, 1)
        } elseif ($_.Temperature -and $_.Temperature -gt 0) {
            $c = [math]::Round(([double]$_.Temperature) - 273.15, 1)
        }
        if ($null -ne $c -and $c -ge 10.0 -and $c -le 125.0) {
            [PSCustomObject]@{
                instanceName = "$($_.Name)"
                tempC = $c
            }
        }
    })
}

[PSCustomObject]@{
    lhmDetected = $lhmDetected
    lhmSensors = @($lhmSensors)
    disks = @($diskTemps)
    acpiZones = @($acpiZones)
} | ConvertTo-Json -Depth 5 -Compress
"#;

        if let Ok(raw) = run_powershell(script) {
            if let Ok(probe) = serde_json::from_str::<PsThermalProbe>(&raw) {
                lhm_detected = lhm_detected || probe.lhm_detected.unwrap_or(false);

                for (idx, d) in probe.disks.unwrap_or_default().into_iter().enumerate() {
                    let dev_id = d
                        .device_id
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("wmi_{}", idx));
                    let model = d
                        .model
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| format!("SSD / Disco #{}", dev_id));
                    let val = d.temperature_c.unwrap_or(0.0);
                    if (5.0..=115.0).contains(&val) && seen_disk_ids.insert(dev_id.clone()) {
                        disk_entries.push(DiskEntry {
                            device_id: dev_id,
                            model,
                            bus_type: d
                                .bus_type
                                .filter(|s| !s.trim().is_empty())
                                .unwrap_or_else(|| "SSD".to_string()),
                            temp_c: val,
                            source: "SMART WMI".to_string(),
                        });
                    }
                }

                for (idx, ls) in probe.lhm_sensors.unwrap_or_default().into_iter().enumerate() {
                    let name = ls.name.unwrap_or_default();
                    let parent = ls.parent.unwrap_or_default().to_lowercase();
                    let val = ls.value.unwrap_or(0.0);
                    if val < 10.0 || val > 125.0 {
                        continue;
                    }
                    let nl = name.to_lowercase();
                    let cat = if parent.contains("cpu")
                        || nl.contains("cpu")
                        || nl.contains("tctl")
                        || nl.contains("tdie")
                        || nl.contains("ccd")
                        || nl.contains("core max")
                        || nl.contains("core average")
                        || nl.contains("package")
                    {
                        has_direct_cpu_sensor = true;
                        "CPU"
                    } else if parent.contains("gpu") || nl.contains("gpu") {
                        "GPU"
                    } else if parent.contains("nvme") || parent.contains("hdd") || parent.contains("ssd") {
                        // Avoid duplicating drives already collected via SMART Nativo / SMART WMI
                        if !disk_entries.is_empty() {
                            continue;
                        }
                        "Almacenamiento"
                    } else {
                        "Placa Base / ACPI"
                    };

                    if seen_names.insert(format!("{}|{}", cat, nl)) {
                        sensors.push(ThermalSensor {
                            id: format!("lhm_{}", idx),
                            name,
                            category: cat.to_string(),
                            temp_c: val,
                            source: "LibreHardwareMonitor".to_string(),
                            detail: None,
                        });
                    }
                }

                for (idx, z) in probe.acpi_zones.unwrap_or_default().into_iter().enumerate() {
                    let val = z.temp_c.unwrap_or(0.0);
                    if (10.0..=125.0).contains(&val) {
                        let inst = z.instance_name.unwrap_or_default();
                        let clean_name = clean_acpi_zone_name(&inst, idx);
                        if seen_names.insert(clean_name.to_lowercase()) {
                            sensors.push(ThermalSensor {
                                id: format!("acpi_{}", idx),
                                name: clean_name,
                                category: "Placa Base / ACPI".to_string(),
                                temp_c: val,
                                source: "ACPI WMI".to_string(),
                                detail: Some("Sensor de placa/zona térmica de Windows".to_string()),
                            });
                        }
                    }
                }
            }
        }
    }

    // Add all physical drives without collapsing identical models
    sensors.extend(build_disk_thermal_sensors(&disk_entries));

    // Supplemental sysinfo components
    let components = Components::new_with_refreshed_list();
    for (idx, comp) in components.iter().enumerate() {
        if let Some(temp) = comp.temperature() {
            let t = f64::from(temp);
            if (10.0..=125.0).contains(&t) {
                let label = comp.label().to_string();
                let ll = label.to_lowercase();
                let cat = if ll.contains("cpu")
                    || ll.contains("package")
                    || ll.contains("tctl")
                    || ll.contains("tdie")
                    || ll.contains("core")
                {
                    has_direct_cpu_sensor = true;
                    "CPU"
                } else if ll.contains("gpu") {
                    "GPU"
                } else if ll.contains("nvme") || ll.contains("ssd") {
                    "Almacenamiento"
                } else {
                    "Placa Base / ACPI"
                };
                if cat == "Almacenamiento" && !disk_entries.is_empty() {
                    continue;
                }
                if seen_names.insert(format!("{}|{}", cat, ll)) {
                    sensors.push(ThermalSensor {
                        id: format!("sys_{}", idx),
                        name: label,
                        category: cat.to_string(),
                        temp_c: round1(t),
                        source: "Sistema".to_string(),
                        detail: None,
                    });
                }
            }
        }
    }

    ThermalSnapshot {
        sampled_at: Local::now().format("%H:%M:%S").to_string(),
        sensors,
        gpu_details,
        has_direct_cpu_sensor,
        lhm_detected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adl_millidegrees_parser_handles_valid_and_invalid_values() {
        assert_eq!(parse_adl_millidegrees_to_c(58_500), Some(58.5));
        assert_eq!(parse_adl_millidegrees_to_c(72), Some(72.0));
        assert_eq!(parse_adl_millidegrees_to_c(0), None);
        assert_eq!(parse_adl_millidegrees_to_c(-5000), None);
        assert_eq!(parse_adl_millidegrees_to_c(250_000), None);
    }

    #[test]
    fn adl_poll_does_not_panic_when_amd_driver_absent() {
        let _ = poll_amd_adl_gpu_details();
    }

    #[test]
    fn parse_storage_temp_descriptor_extracts_valid_nvme_temp() {
        let mut buf = [0u8; 56];
        buf[0..4].copy_from_slice(&40u32.to_le_bytes());
        buf[4..8].copy_from_slice(&56u32.to_le_bytes());
        buf[8..10].copy_from_slice(&87i16.to_le_bytes()); // crit
        buf[10..12].copy_from_slice(&83i16.to_le_bytes()); // warn
        buf[12..14].copy_from_slice(&2u16.to_le_bytes()); // infoCount = 2
        // Sensor 0 at offset 24: index=0, temp=60C
        buf[24..26].copy_from_slice(&0u16.to_le_bytes());
        buf[26..28].copy_from_slice(&60i16.to_le_bytes());
        assert_eq!(parse_storage_temp_descriptor(&buf), Some(60.0));
        assert_eq!(parse_storage_temp_descriptor(&buf[..20]), None);
    }

    #[test]
    fn parse_nvme_health_log_converts_kelvin_to_celsius() {
        let mut buf = [0u8; 48 + 512];
        // 332 K -> 58.85°C -> 58.9°C
        buf[49..51].copy_from_slice(&332u16.to_le_bytes());
        assert_eq!(parse_nvme_health_log_temp_c(&buf), Some(58.9));

        buf[49..51].copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(parse_nvme_health_log_temp_c(&buf), None);

        buf[49..51].copy_from_slice(&600u16.to_le_bytes());
        assert_eq!(parse_nvme_health_log_temp_c(&buf), None);
    }

    #[test]
    fn build_disk_thermal_sensors_keeps_two_identical_nvme_models() {
        let disks = vec![
            DiskEntry {
                device_id: "0".to_string(),
                model: "Samsung SSD 980 PRO 1TB".to_string(),
                bus_type: "NVMe".to_string(),
                temp_c: 44.0,
                source: "SMART Nativo".to_string(),
            },
            DiskEntry {
                device_id: "1".to_string(),
                model: "Samsung SSD 980 PRO 1TB".to_string(),
                bus_type: "NVMe".to_string(),
                temp_c: 47.0,
                source: "SMART Nativo".to_string(),
            },
        ];
        let sensors = build_disk_thermal_sensors(&disks);
        assert_eq!(sensors.len(), 2);
        assert_eq!(sensors[0].id, "disk_0");
        assert_eq!(sensors[1].id, "disk_1");
        assert_eq!(sensors[0].name, "Samsung SSD 980 PRO 1TB (Disco #0)");
        assert_eq!(sensors[1].name, "Samsung SSD 980 PRO 1TB (Disco #1)");
    }

    #[test]
    fn native_storage_and_shared_memory_probes_do_not_panic() {
        let _ = win_storage_shm::poll_native_storage_temps();
        let _ = win_storage_shm::poll_shared_memory_sensors();
    }

    #[test]
    fn watchdog_temps_poll_does_not_panic() {
        let _ = poll_watchdog_temps();
    }
}

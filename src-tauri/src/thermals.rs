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

[PSCustomObject]@{
    lhmDetected = $lhmDetected
    lhmSensors = @($lhmSensors)
    disks = @($diskTemps)
    acpiZones = @($acpiZones)
} | ConvertTo-Json -Depth 5 -Compress
"#;

        if let Ok(raw) = run_powershell(script) {
            if let Ok(probe) = serde_json::from_str::<PsThermalProbe>(&raw) {
                lhm_detected = probe.lhm_detected.unwrap_or(false);
                for (idx, ls) in probe.lhm_sensors.unwrap_or_default().into_iter().enumerate() {
                    let name = ls.name.unwrap_or_default();
                    let parent = ls.parent.unwrap_or_default().to_lowercase();
                    let val = ls.value.unwrap_or(0.0);
                    if val < 10.0 || val > 125.0 {
                        continue;
                    }
                    let nl = name.to_lowercase();
                    let cat = if parent.contains("cpu") || nl.contains("cpu") || nl.contains("tctl") || nl.contains("package") {
                        has_direct_cpu_sensor = true;
                        "CPU"
                    } else if parent.contains("gpu") || nl.contains("gpu") {
                        "GPU"
                    } else if parent.contains("nvme") || parent.contains("hdd") || parent.contains("ssd") {
                        "Almacenamiento"
                    } else {
                        "Placa Base / ACPI"
                    };

                    if seen_names.insert(nl) {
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

                for (idx, d) in probe.disks.unwrap_or_default().into_iter().enumerate() {
                    let model = d.model.unwrap_or_else(|| "SSD / Disco".to_string());
                    let val = d.temperature_c.unwrap_or(0.0);
                    if val > 0.0 && seen_names.insert(model.to_lowercase()) {
                        sensors.push(ThermalSensor {
                            id: format!("disk_{}", idx),
                            name: model,
                            category: "Almacenamiento".to_string(),
                            temp_c: val,
                            source: "SMART".to_string(),
                            detail: d.bus_type,
                        });
                    }
                }

                for (idx, z) in probe.acpi_zones.unwrap_or_default().into_iter().enumerate() {
                    let val = z.temp_c.unwrap_or(0.0);
                    if val >= 10.0 && val <= 125.0 {
                        let inst = z.instance_name.unwrap_or_else(|| format!("Zona {}", idx + 1));
                        let clean_name = if inst.to_uppercase().contains("TZ") {
                            format!("Zona Térmica ACPI #{}", idx + 1)
                        } else {
                            inst
                        };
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

    // Supplemental sysinfo components
    let components = Components::new_with_refreshed_list();
    for (idx, comp) in components.iter().enumerate() {
        if let Some(temp) = comp.temperature() {
            let t = f64::from(temp);
            if (10.0..=125.0).contains(&t) {
                let label = comp.label().to_string();
                if seen_names.insert(label.to_lowercase()) {
                    let ll = label.to_lowercase();
                    let cat = if ll.contains("cpu") || ll.contains("package") || ll.contains("tctl") || ll.contains("core") {
                        has_direct_cpu_sensor = true;
                        "CPU"
                    } else if ll.contains("gpu") {
                        "GPU"
                    } else if ll.contains("nvme") || ll.contains("ssd") {
                        "Almacenamiento"
                    } else {
                        "Placa Base / ACPI"
                    };
                    sensors.push(ThermalSensor {
                        id: format!("sys_{}", idx),
                        name: label,
                        category: cat.to_string(),
                        temp_c: (t * 10.0).round() / 10.0,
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
}

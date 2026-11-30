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
    pub name: String,
    pub temp_c: f64,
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
        name: p[0].to_string(),
        temp_c,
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

    let gpu_details = poll_nvidia_gpu_details();
    if let Some(gpu) = &gpu_details {
        seen_names.insert(gpu.name.to_lowercase());
        sensors.push(ThermalSensor {
            id: "gpu_nvidia_core".to_string(),
            name: gpu.name.clone(),
            category: "GPU".to_string(),
            temp_c: gpu.temp_c,
            source: "NVIDIA NVML".to_string(),
            detail: gpu.fan_percent.map(|f| format!("Ventilador {}%", f)),
        });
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

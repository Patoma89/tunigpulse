use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CpuVendor {
    Amd,
    Intel,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CpuArchClass {
    AmdRyzenX3DDualCcd,
    AmdRyzenX3D,
    AmdRyzenModern,
    IntelHybrid,
    Standard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChassisType {
    Desktop,
    Laptop,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuProfile {
    pub name: String,
    pub vendor: CpuVendor,
    pub arch_class: CpuArchClass,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub base_clock_mhz: u32,
    pub socket: String,
    pub l2_cache_kb: u32,
    pub l3_cache_kb: u32,
    pub virtualization_enabled: Option<bool>,
    pub amd_chipset_driver_ok: Option<bool>,
    pub amd_3dvcache_service_running: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MotherboardProfile {
    pub manufacturer: String,
    pub product: String,
    pub bios_vendor: String,
    pub bios_version: String,
    pub bios_date: String,
    pub secure_boot_enabled: Option<bool>,
    pub tpm_present: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    pub name: String,
    pub manufacturer: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RamModuleInfo {
    pub manufacturer: String,
    pub part_number: String,
    pub capacity_gb: f64,
    pub configured_speed_mhz: u32,
    pub rated_speed_mhz: u32,
    pub memory_type: String,
    pub device_locator: String,
    pub bank_label: String,
    pub voltage_mv: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RamProfile {
    pub total_gb: f64,
    pub module_count: usize,
    pub total_slots: usize,
    pub memory_type: String,
    pub configured_speed_mhz: u32,
    pub rated_speed_mhz: u32,
    pub channel_mode: String,
    pub suspected_wrong_slots: bool,
    pub suspected_no_xmp: bool,
    pub modules: Vec<RamModuleInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub name: String,
    pub vram_gb: f64,
    pub driver_version: String,
    pub driver_date: String,
    pub rebar_enabled: Option<bool>,
    pub pcie_link_info: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub model: String,
    pub media_type: String,
    pub bus_type: String,
    pub mount_points: Vec<String>,
    pub total_gb: f64,
    pub free_gb: f64,
    pub free_percent: f64,
    pub health_status: String,
    pub wear_percent: Option<u32>,
    pub temperature_c: Option<i32>,
    pub read_errors: Option<u64>,
    pub write_errors: Option<u64>,
    pub power_on_hours: Option<u64>,
    pub temp_max_c: Option<i32>,
    pub start_stop_count: Option<u64>,
    pub smart_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub device_name: String,
    pub friendly_name: String,
    pub is_primary: bool,
    pub width: u32,
    pub height: u32,
    pub current_hz: u32,
    pub max_supported_hz: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerAndGamingConfig {
    pub active_plan_guid: String,
    pub active_plan_name: String,
    pub plan_kind: String,
    pub game_mode_enabled: bool,
    pub game_dvr_background_recording: bool,
    pub hags_enabled: Option<bool>,
    pub vbs_enabled: Option<bool>,
    pub pagefile_on_hdd_when_ssd_exists: bool,
    pub pagefile_locations: Vec<String>,
    pub startup_app_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MinidumpInfo {
    pub file_name: String,
    pub modified_at: String,
    pub size_kb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OsProfile {
    pub os_name: String,
    pub os_version: String,
    pub build_number: String,
    pub hostname: String,
    pub uptime_hours: f64,
    pub chassis: ChassisType,
    pub minidumps: Vec<MinidumpInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemProfile {
    pub scanned_at: String,
    pub cpu: CpuProfile,
    pub motherboard: MotherboardProfile,
    pub ram: RamProfile,
    pub gpus: Vec<GpuInfo>,
    pub disks: Vec<DiskInfo>,
    pub monitors: Vec<MonitorInfo>,
    pub audio_devices: Vec<AudioDeviceInfo>,
    pub power_and_gaming: PowerAndGamingConfig,
    pub os: OsProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuditSeverity {
    Critical,
    Warning,
    Optimal,
    Info,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditFinding {
    pub id: String,
    pub category: String,
    pub severity: AuditSeverity,
    pub title: String,
    pub summary: String,
    pub why_it_matters: String,
    pub hardware_context: String,
    pub recommended_action: String,
    pub action_kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaselineSnapshot {
    pub captured_at: String,
    pub initial_health_score: u8,
    pub initial_c_free_gb: f64,
    pub initial_startup_count: usize,
    pub initial_critical_count: usize,
    pub initial_warning_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemAuditResponse {
    pub profile: SystemProfile,
    pub findings: Vec<AuditFinding>,
    pub health_score: u8,
    pub baseline: Option<BaselineSnapshot>,
    pub is_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopProcessInfo {
    pub name: String,
    pub pid: u32,
    pub cpu_percent: f32,
    pub memory_mb: f64,
    pub can_close: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveTelemetry {
    pub cpu_usage_percent: f32,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub ram_usage_percent: f64,
    pub net_rx_kbps: f64,
    pub net_tx_kbps: f64,
    pub gpu_temp_c: Option<i32>,
    pub gpu_usage_percent: Option<u32>,
    pub top_processes: Vec<TopProcessInfo>,
}

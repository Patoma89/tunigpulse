import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  AppUpdateInfo,
  BenchmarkResult,
  CleanExecutionResult,
  CleanScanSummary,
  CrashDoctorReport,
  DebloatActionResult,
  DebloatScanState,
  DismCleanupResult,
  DnsBenchmarkResult,
  DriverAuditSummary,
  DriverBackupResult,
  EssentialAppItem,
  EssentialInstallResult,
  GamingBoostState,
  LivePingSample,
  LiveTelemetry,
  NetworkAuditState,
  PingTestReport,
  ProLabScanReport,
  QuickRadarPath,
  RepairCommandResult,
  SecurityCenterState,
  SpaceRadarResult,
  StartupItem,
  SystemAuditResponse,
  ThermalSnapshot,
  TweakActionResult,
  TweakItem,
  WindowsUpdateDriverItem,
  WingetUpgradeItem,
  WingetUpgradeResult,
  ZenTimingsAnalysis,
} from "../types/system";

export async function fetchSystemAudit(forceRefresh = false): Promise<SystemAuditResponse> {
  return invoke<SystemAuditResponse>("get_system_audit", { forceRefresh });
}

export async function fetchLiveTelemetry(): Promise<LiveTelemetry> {
  return invoke<LiveTelemetry>("get_live_telemetry");
}

export async function fetchSupportReport(privacyMode = false): Promise<string> {
  return invoke<string>("generate_support_report", { privacyMode });
}

export async function openDisplaySettings(): Promise<void> {
  return invoke<void>("open_display_settings");
}

export async function openPowerSettings(): Promise<void> {
  return invoke<void>("open_power_settings");
}

export async function scanCleaner(): Promise<CleanScanSummary> {
  return invoke<CleanScanSummary>("scan_cleaner");
}

export async function runCleanup(targetIds: string[]): Promise<CleanExecutionResult> {
  return invoke<CleanExecutionResult>("run_cleanup", { targetIds });
}

export async function runDismCleanup(): Promise<DismCleanupResult> {
  return invoke<DismCleanupResult>("run_dism_cleanup");
}

export async function scanSpaceRadar(
  rootPath: string,
  minSizeMb: number
): Promise<SpaceRadarResult> {
  return invoke<SpaceRadarResult>("scan_space_radar", { rootPath, minSizeMb });
}

export async function revealInExplorer(path: string): Promise<void> {
  return invoke<void>("reveal_in_explorer", { path });
}

export async function moveToRecycleBin(path: string): Promise<void> {
  return invoke<void>("move_to_recycle_bin", { path });
}

export async function getQuickRadarPaths(): Promise<QuickRadarPath[]> {
  return invoke<QuickRadarPath[]>("get_quick_radar_paths");
}

export async function getTweaks(): Promise<TweakItem[]> {
  return invoke<TweakItem[]>("get_tweaks");
}

export async function applyTweak(
  tweakId: string,
  enable: boolean
): Promise<TweakActionResult> {
  return invoke<TweakActionResult>("apply_tweak", { tweakId, enable });
}

export async function getGamingState(): Promise<GamingBoostState> {
  return invoke<GamingBoostState>("get_gaming_state");
}

export async function activateGamingBoost(
  appExes: string[],
  pauseSearchIndexer: boolean
): Promise<GamingBoostState> {
  return invoke<GamingBoostState>("activate_gaming_boost", {
    appExes,
    pauseSearchIndexer,
  });
}

export async function deactivateGamingBoost(
  relaunchApps: boolean
): Promise<GamingBoostState> {
  return invoke<GamingBoostState>("deactivate_gaming_boost", { relaunchApps });
}

export async function listStartupItems(): Promise<StartupItem[]> {
  return invoke<StartupItem[]>("list_startup_items");
}

export async function toggleStartupItem(
  scope: string,
  name: string,
  enable: boolean
): Promise<void> {
  return invoke<void>("toggle_startup_item", { scope, name, enable });
}

export async function getSecurityCenterState(): Promise<SecurityCenterState> {
  return invoke<SecurityCenterState>("get_security_center_state");
}

export async function revertRollbackEntry(tweakId: string): Promise<string> {
  return invoke<string>("revert_rollback_entry", { tweakId });
}

export async function revertAllRollbacks(): Promise<number> {
  return invoke<number>("revert_all_rollbacks");
}

export async function createRestorePoint(description: string): Promise<string> {
  return invoke<string>("create_restore_point", { description });
}

export async function getNetworkAudit(): Promise<NetworkAuditState> {
  return invoke<NetworkAuditState>("get_network_audit");
}

export async function runPingJitterTest(
  customHost?: string | null
): Promise<PingTestReport> {
  return invoke<PingTestReport>("run_ping_jitter_test", {
    customHost: customHost && customHost.trim().length > 0 ? customHost.trim() : null,
  });
}

export async function pingSingleSample(host: string): Promise<LivePingSample> {
  return invoke<LivePingSample>("ping_single_sample", { host });
}

export async function setEthernetEeeTweak(
  interfaceAlias: string,
  registryKeyword: string,
  disableEee: boolean
): Promise<string> {
  return invoke<string>("set_ethernet_eee_tweak", {
    interfaceAlias,
    registryKeyword,
    disableEee,
  });
}

export async function runDnsBenchmark(): Promise<DnsBenchmarkResult[]> {
  return invoke<DnsBenchmarkResult[]>("run_dns_benchmark");
}

export async function applyDnsProvider(
  interfaceIndex: number,
  interfaceAlias: string,
  providerName: string,
  servers: string[]
): Promise<string> {
  return invoke<string>("apply_dns_provider", {
    interfaceIndex,
    interfaceAlias,
    providerName,
    servers,
  });
}

export async function setNetworkThrottlingTweak(
  disableThrottling: boolean
): Promise<string> {
  return invoke<string>("set_network_throttling_tweak", { disableThrottling });
}

export async function flushDnsCache(): Promise<string> {
  return invoke<string>("flush_dns_cache");
}

export async function scanDebloat(): Promise<DebloatScanState> {
  return invoke<DebloatScanState>("scan_debloat");
}

export async function removeBloatPackages(
  ids: string[]
): Promise<DebloatActionResult> {
  return invoke<DebloatActionResult>("remove_bloat_packages", { ids });
}

export async function setAntiReinstallPolicy(enable: boolean): Promise<string> {
  return invoke<string>("set_anti_reinstall_policy", { enable });
}

export async function listWingetUpgrades(): Promise<WingetUpgradeItem[]> {
  return invoke<WingetUpgradeItem[]>("list_winget_upgrades");
}

export async function runWingetUpgrade(
  appIds: string[]
): Promise<WingetUpgradeResult> {
  return invoke<WingetUpgradeResult>("run_winget_upgrade", { appIds });
}

export async function getAdminStatus(): Promise<boolean> {
  return invoke<boolean>("get_admin_status");
}

export async function relaunchAsAdmin(): Promise<void> {
  return invoke<void>("relaunch_as_admin");
}

export async function scanCrashDoctor(): Promise<CrashDoctorReport> {
  return invoke<CrashDoctorReport>("scan_crash_doctor");
}

export async function runWindowsRepair(action: string): Promise<RepairCommandResult> {
  return invoke<RepairCommandResult>("run_windows_repair", { action });
}

export async function resetBaseline(): Promise<void> {
  return invoke<void>("reset_baseline");
}

export async function hideToTray(): Promise<void> {
  return invoke<void>("hide_to_tray");
}

export async function getThermalSnapshot(forceWmi = false): Promise<ThermalSnapshot> {
  return invoke<ThermalSnapshot>("get_thermal_snapshot", { forceWmi });
}

export async function checkAppUpdate(): Promise<AppUpdateInfo> {
  return invoke<AppUpdateInfo>("check_app_update");
}

export async function downloadAndLaunchUpdate(
  downloadUrl: string,
  expectedSha256?: string | null
): Promise<string> {
  return invoke<string>("download_and_launch_update", {
    downloadUrl,
    expectedSha256: expectedSha256 ?? null,
  });
}

export async function openExternalUrl(url: string): Promise<void> {
  return invoke<void>("open_external_url", { url });
}

export async function scanInstalledDrivers(): Promise<DriverAuditSummary> {
  return invoke<DriverAuditSummary>("scan_installed_drivers");
}

export async function checkWindowsUpdateDrivers(): Promise<WindowsUpdateDriverItem[]> {
  return invoke<WindowsUpdateDriverItem[]>("check_windows_update_drivers");
}

export async function openWindowsOptionalUpdates(): Promise<void> {
  return invoke<void>("open_windows_optional_updates");
}

export async function backupThirdPartyDrivers(): Promise<DriverBackupResult> {
  return invoke<DriverBackupResult>("backup_third_party_drivers");
}

export async function listEssentialApps(): Promise<EssentialAppItem[]> {
  return invoke<EssentialAppItem[]>("list_essential_apps");
}

export async function installEssentialApps(
  wingetIds: string[]
): Promise<EssentialInstallResult> {
  return invoke<EssentialInstallResult>("install_essential_apps", { wingetIds });
}

export async function getAppSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("get_app_settings");
}

export async function saveAppSettings(newSettings: AppSettings): Promise<AppSettings> {
  return invoke<AppSettings>("save_app_settings", { newSettings });
}

export async function runExpressBenchmark(note?: string): Promise<BenchmarkResult> {
  return invoke<BenchmarkResult>("run_express_benchmark", {
    note: note && note.trim().length > 0 ? note.trim() : null,
  });
}

export async function getBenchmarkHistory(): Promise<BenchmarkResult[]> {
  return invoke<BenchmarkResult[]>("get_benchmark_history");
}

export async function deleteBenchmarkRun(id: string): Promise<BenchmarkResult[]> {
  return invoke<BenchmarkResult[]>("delete_benchmark_run", { id });
}

export async function clearBenchmarkHistory(): Promise<void> {
  return invoke<void>("clear_benchmark_history");
}

export async function restartAudioServices(): Promise<string> {
  return invoke<string>("restart_audio_services");
}

export async function terminateUserProcess(pid: number, name: string): Promise<string> {
  return invoke<string>("terminate_user_process", { pid, name });
}

export async function scanProLab(forceRefresh = false): Promise<ProLabScanReport> {
  return invoke<ProLabScanReport>("scan_pro_lab", { forceRefresh });
}

export async function toggleProlabWpbtBlock(enable: boolean): Promise<string> {
  return invoke<string>("toggle_prolab_wpbt_block", { enable });
}

export async function toggleProlabHddSpindown(enable: boolean): Promise<string> {
  return invoke<string>("toggle_prolab_hdd_spindown", { enable });
}

export async function toggleProlabHags(enable: boolean): Promise<string> {
  return invoke<string>("toggle_prolab_hags", { enable });
}

export async function toggleProlabIniMode(enable: boolean): Promise<string> {
  return invoke<string>("toggle_prolab_ini_mode", { enable });
}

export async function analyzeZentimings(rawText: string): Promise<ZenTimingsAnalysis> {
  return invoke<ZenTimingsAnalysis>("analyze_zentimings", { rawText });
}

export async function clearZentimingsAnalysis(): Promise<void> {
  return invoke<void>("clear_zentimings_analysis");
}

export async function launchZentimings(): Promise<string> {
  return invoke<string>("launch_zentimings");
}

export async function toggleProlabPciMsi(
  pnpInstanceId: string,
  deviceName: string,
  enable: boolean
): Promise<string> {
  return invoke<string>("toggle_prolab_pci_msi", {
    pnpInstanceId,
    deviceName,
    enable,
  });
}

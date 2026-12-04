export type CpuVendor = "amd" | "intel" | "other";

export type CpuArchClass =
  | "amdRyzenX3DDualCcd"
  | "amdRyzenX3D"
  | "amdRyzenModern"
  | "intelHybrid"
  | "standard";

export type ChassisType = "desktop" | "laptop" | "unknown";

export interface CpuProfile {
  name: string;
  vendor: CpuVendor;
  archClass: CpuArchClass;
  physicalCores: number;
  logicalCores: number;
  baseClockMhz: number;
  socket: string;
  l2CacheKb: number;
  l3CacheKb: number;
  virtualizationEnabled: boolean | null;
  amdChipsetDriverOk: boolean | null;
  amd3dvcacheServiceRunning: boolean | null;
}

export interface MotherboardProfile {
  manufacturer: string;
  product: string;
  biosVendor: string;
  biosVersion: string;
  biosDate: string;
  secureBootEnabled: boolean | null;
  tpmPresent: boolean | null;
}

export interface AudioDeviceInfo {
  name: string;
  manufacturer: string;
  status: string;
}

export interface RamModuleInfo {
  manufacturer: string;
  partNumber: string;
  capacityGb: number;
  configuredSpeedMhz: number;
  ratedSpeedMhz: number;
  memoryType: string;
  deviceLocator: string;
  bankLabel: string;
  voltageMv: number | null;
}

export interface RamProfile {
  totalGb: number;
  moduleCount: number;
  totalSlots: number;
  memoryType: string;
  configuredSpeedMhz: number;
  ratedSpeedMhz: number;
  channelMode: string;
  suspectedWrongSlots: boolean;
  suspectedNoXmp: boolean;
  modules: RamModuleInfo[];
}

export interface GpuInfo {
  name: string;
  vramGb: number;
  driverVersion: string;
  driverDate: string;
  rebarEnabled: boolean | null;
  pcieLinkInfo: string | null;
}

export interface DiskInfo {
  model: string;
  mediaType: string;
  busType: string;
  mountPoints: string[];
  totalGb: number;
  freeGb: number;
  freePercent: number;
  healthStatus: string;
  wearPercent: number | null;
  temperatureC: number | null;
  readErrors: number | null;
  writeErrors: number | null;
  powerOnHours: number | null;
  tempMaxC: number | null;
  startStopCount: number | null;
  smartAvailable: boolean;
}

export interface MonitorInfo {
  deviceName: string;
  friendlyName: string;
  isPrimary: boolean;
  width: number;
  height: number;
  currentHz: number;
  maxSupportedHz: number;
}

export interface PowerAndGamingConfig {
  activePlanGuid: string;
  activePlanName: string;
  planKind: string;
  gameModeEnabled: boolean;
  gameDvrBackgroundRecording: boolean;
  hagsEnabled: boolean | null;
  vbsEnabled: boolean | null;
  pagefileOnHddWhenSsdExists: boolean;
  pagefileLocations: string[];
  startupAppCount: number;
}

export interface MinidumpInfo {
  fileName: string;
  modifiedAt: string;
  sizeKb: number;
}

export interface OsProfile {
  osName: string;
  osVersion: string;
  buildNumber: string;
  hostname: string;
  uptimeHours: number;
  chassis: ChassisType;
  minidumps: MinidumpInfo[];
}

export interface SystemProfile {
  scannedAt: string;
  cpu: CpuProfile;
  motherboard: MotherboardProfile;
  ram: RamProfile;
  gpus: GpuInfo[];
  disks: DiskInfo[];
  monitors: MonitorInfo[];
  audioDevices: AudioDeviceInfo[];
  powerAndGaming: PowerAndGamingConfig;
  os: OsProfile;
}

export type AuditSeverity = "critical" | "warning" | "optimal" | "info";

export interface AuditFinding {
  id: string;
  category: string;
  severity: AuditSeverity;
  title: string;
  summary: string;
  whyItMatters: string;
  hardwareContext: string;
  recommendedAction: string;
  actionKind: string | null;
}

export interface BaselineSnapshot {
  capturedAt: string;
  initialHealthScore: number;
  initialCFreeGb: number;
  initialStartupCount: number;
  initialCriticalCount: number;
  initialWarningCount: number;
}

export interface SystemAuditResponse {
  profile: SystemProfile;
  findings: AuditFinding[];
  healthScore: number;
  baseline: BaselineSnapshot | null;
  isAdmin: boolean;
}

export interface TopProcessInfo {
  name: string;
  pid: number;
  cpuPercent: number;
  memoryMb: number;
  canClose: boolean;
}

export interface LiveTelemetry {
  cpuUsagePercent: number;
  ramUsedGb: number;
  ramTotalGb: number;
  ramUsagePercent: number;
  netRxKbps: number;
  netTxKbps: number;
  gpuTempC: number | null;
  gpuUsagePercent: number | null;
  topProcesses: TopProcessInfo[];
}

export type NavTabId =
  | "dashboard"
  | "hardware"
  | "prolab"
  | "thermals"
  | "benchmark"
  | "cleaner"
  | "tweaks"
  | "gaming"
  | "network"
  | "debloat"
  | "maintenance"
  | "security";

export type CleanTier = "routineSafe" | "maintenanceAdvanced";

export interface CleanTarget {
  id: string;
  name: string;
  tier: CleanTier;
  category: string;
  description: string;
  safetyNote: string;
  warningNote: string | null;
  blockedReason: string | null;
  sizeBytes: number;
  sizeMb: number;
  fileCount: number;
  defaultSelected: boolean;
  pathsPreview: string[];
}

export interface SteamRedistItem {
  gameName: string;
  folderPath: string;
  sizeBytes: number;
  sizeMb: number;
}

export interface CleanScanSummary {
  scannedAt: string;
  routineTargets: CleanTarget[];
  advancedTargets: CleanTarget[];
  steamRedists: SteamRedistItem[];
  totalRoutineMb: number;
  totalAdvancedMb: number;
}

export interface CleanTargetResult {
  id: string;
  name: string;
  freedBytes: number;
  freedMb: number;
  deletedFiles: number;
  skippedLocked: number;
  error: string | null;
}

export interface CleanExecutionResult {
  totalFreedBytes: number;
  totalFreedMb: number;
  totalDeletedFiles: number;
  totalSkippedLocked: number;
  results: CleanTargetResult[];
}

export interface DismCleanupResult {
  success: boolean;
  summary: string;
  freedEstimateMb: number;
}

export interface LargeFileEntry {
  name: string;
  path: string;
  sizeBytes: number;
  sizeMb: number;
  extension: string;
  modifiedAt: string;
  category: string;
}

export interface LargeFolderEntry {
  name: string;
  path: string;
  sizeBytes: number;
  sizeMb: number;
  fileCount: number;
}

export interface SpaceRadarResult {
  rootPath: string;
  scannedFiles: number;
  totalScannedGb: number;
  durationMs: number;
  topFiles: LargeFileEntry[];
  topFolders: LargeFolderEntry[];
}

export type QuickRadarPath = [string, string];

export type TweakApplicability =
  | "recommended"
  | "optional"
  | "notRecommended"
  | "blocked";

export interface TweakItem {
  id: string;
  name: string;
  category: string;
  description: string;
  hardwareReason: string;
  impactLabel: string;
  applicability: TweakApplicability;
  isApplied: boolean;
  hasRollback: boolean;
  requiresReboot: boolean;
  blockedReason: string | null;
  extraMetric: string | null;
}

export interface TweakActionResult {
  tweakId: string;
  applied: boolean;
  message: string;
}

export interface GamingCandidateApp {
  exeName: string;
  displayName: string;
  category: string;
  ramMb: number;
  processCount: number;
  exePath: string;
}

export interface ClosedAppRecord {
  exeName: string;
  displayName: string;
  exePath: string;
}

export interface ActiveBoostSession {
  startedAt: string;
  pausedWsearch: boolean;
  closedApps: ClosedAppRecord[];
  estimatedFreedMb: number;
  autoTriggeredBy: string | null;
}

export interface GamingBoostState {
  isActive: boolean;
  activeSession: ActiveBoostSession | null;
  runningCandidates: GamingCandidateApp[];
  wsearchRunning: boolean;
  availableRamGb: number;
  recoveredBoostNotice: string | null;
}

export interface StartupItem {
  id: string;
  name: string;
  command: string;
  scope: string;
  scopeLabel: string;
  enabled: boolean;
  isProtected: boolean;
  protectionNote: string | null;
}

export interface RollbackEntry {
  id: string;
  tweakId: string;
  tweakName: string;
  category: string;
  appliedAt: string;
  summary: string;
}

export interface RestorePointInfo {
  sequenceNumber: number;
  description: string;
  creationTime: string;
  restorePointType: string;
}

export interface SecurityCenterState {
  journalPath: string;
  entries: RollbackEntry[];
  restorePoints: RestorePointInfo[];
  recoveredBoostNotice: string | null;
}

export interface NetworkAdapterInfo {
  interfaceIndex: number;
  name: string;
  description: string;
  mediaType: string;
  linkSpeedMbps: number;
  isVirtualVpn: boolean;
  wifiBand: string | null;
  currentDns: string[];
}

export interface NetworkAuditState {
  primaryAdapter: NetworkAdapterInfo | null;
  adapters: NetworkAdapterInfo[];
  activeVpnNames: string[];
  defaultGatewayIp: string | null;
  ethernet100mbpsTrap: boolean;
  wifi24ghzTrap: boolean;
  throttlingDisabled: boolean;
  hasThrottlingRollback: boolean;
  hasDnsRollback: boolean;
  eeeRegistryKeyword: string | null;
  eeeDisplayName: string | null;
  eeeEnabled: boolean | null;
  hasEeeRollback: boolean;
}

export interface PingNodeResult {
  label: string;
  host: string;
  region: string;
  minMs: number;
  avgMs: number;
  maxMs: number;
  jitterMs: number;
  packetLossPercent: number;
  reachable: boolean;
}

export interface NetworkDiagnosis {
  verdict: string;
  severity: "optimal" | "warning" | "critical";
  summary: string;
  recommendation: string;
}

export interface PingTestReport {
  nodes: PingNodeResult[];
  diagnosis: NetworkDiagnosis;
}

export interface LivePingSample {
  host: string;
  rttMs: number | null;
  reachable: boolean;
  timestamp: string;
}

export interface DnsBenchmarkResult {
  providerName: string;
  primaryIp: string;
  secondaryIp: string;
  avgQueryMs: number | null;
  reachable: boolean;
  isCurrent: boolean;
  useCase: string;
  isIspCurrent: boolean;
}

export type BloatTier = "safeBloat" | "optionalApp" | "oemDetected";

export interface BloatItem {
  id: string;
  packageName: string;
  displayName: string;
  tier: BloatTier;
  category: string;
  description: string;
  safetyNote: string;
  blockedReason: string | null;
  installed: boolean;
  wingetId: string | null;
  oemGuidance: string | null;
}

export interface DebloatScanState {
  safeItems: BloatItem[];
  optionalItems: BloatItem[];
  oemItems: BloatItem[];
  antiReinstallEnabled: boolean;
  hasAntiReinstallRollback: boolean;
  onedriveFoldersRedirected: boolean;
}

export interface DebloatActionResult {
  removed: string[];
  failed: string[];
  message: string;
}

export interface WingetUpgradeItem {
  name: string;
  id: string;
  installedVersion: string;
  availableVersion: string;
  source: string;
}

export interface WingetUpgradeResult {
  updatedIds: string[];
  failedIds: string[];
  outputSummary: string;
}

export interface CrashEventEntry {
  timestamp: string;
  category: string;
  severity: "critical" | "warning" | "info";
  source: string;
  summary: string;
  guidance: string;
}

export interface BrokenDeviceEntry {
  name: string;
  pnpClass: string;
  errorCode: number;
  errorDescription: string;
  isManualDisable: boolean;
}

export interface CrashDoctorReport {
  scannedAt: string;
  stabilityStatus: string;
  gpuTdrCount: number;
  wheaCount: number;
  kernelPowerCount: number;
  appCrashCount: number;
  events: CrashEventEntry[];
  brokenDevices: BrokenDeviceEntry[];
}

export interface RepairCommandResult {
  action: string;
  success: boolean;
  exitCode: number;
  durationSecs: number;
  summary: string;
  outputLog: string;
}

export interface ThermalSensor {
  id: string;
  name: string;
  category: string;
  tempC: number;
  source: string;
  detail: string | null;
}

export interface GpuThermalDetails {
  vendor: string;
  name: string;
  tempC: number;
  hotspotTempC: number | null;
  fanPercent: number | null;
  powerW: number | null;
  powerLimitW: number | null;
  coreClockMhz: number | null;
  memClockMhz: number | null;
  gpuUtilPercent: number | null;
  vramUsedMb: number | null;
  vramTotalMb: number | null;
}

export interface ThermalSnapshot {
  sampledAt: string;
  sensors: ThermalSensor[];
  gpuDetails: GpuThermalDetails | null;
  hasDirectCpuSensor: boolean;
  lhmDetected: boolean;
}

export interface AppUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseUrl: string;
  installerUrl: string | null;
  expectedSha256: string | null;
  releaseNotes: string;
  publishedAt: string;
}

export type DriverStatus = "optimal" | "aging" | "outdated" | "unknown";

export interface InstalledDriverEntry {
  deviceName: string;
  category: string;
  provider: string;
  version: string;
  driverDate: string;
  ageMonths: number | null;
  status: DriverStatus;
  statusNote: string;
  vendorUrl: string | null;
  vendorLabel: string | null;
}

export interface DriverAuditSummary {
  scannedAt: string;
  totalScanned: number;
  outdatedCount: number;
  agingCount: number;
  drivers: InstalledDriverEntry[];
}

export interface WindowsUpdateDriverItem {
  title: string;
  driverModel: string;
  driverClass: string;
  driverVerDate: string;
  sizeMb: number;
  isMandatory: boolean;
}

export interface DriverBackupResult {
  backupDir: string;
  exportedCount: number;
  message: string;
}

export interface EssentialAppItem {
  wingetId: string;
  name: string;
  category: string;
  description: string;
  installed: boolean;
}

export interface EssentialInstallResult {
  installedIds: string[];
  failedIds: string[];
  summary: string;
}

export interface AppSettings {
  minimizeToTrayOnClose: boolean;
  backgroundThermalAlerts: boolean;
  cpuWarnC: number;
  cpuCritC: number;
  gpuWarnC: number;
  gpuCritC: number;
  ssdWarnC: number;
  ssdCritC: number;
  autoGamingEnabled: boolean;
  autoGamingPauseWsearch: boolean;
  autoGamingExes: string[];
  privacyMode: boolean;
}

export interface BenchmarkProgressEvent {
  stage: string;
  percent: number;
  message: string;
}

export interface BenchmarkResult {
  id: string;
  timestamp: string;
  note: string | null;
  scoringVersion?: number;
  cpuSingleScore: number;
  cpuMultiScore: number;
  cpuScore?: number;
  cpuThreadsUsed: number;
  gpuAvailable: boolean;
  gpuScore: number;
  gpuName: string;
  gpuBackend: string;
  gpuGflopsEst: number;
  gpuVramBwGbps: number;
  gpuPeakTempC: number | null;
  gpuError: string | null;
  ramBwGbps?: number;
  ramLatencyNs?: number;
  ramScore?: number;
  ssdSeqReadMbps: number;
  ssdSeqWriteMbps: number;
  ssdRand4kMbps: number;
  ssdScore: number;
  netPingMs: number | null;
  netJitterMs: number | null;
  netScore: number;
  overallScore: number;
  tierLabel: string;
  durationSecs: number;
}

export interface OemInjectorItem {
  name: string;
  kind: string;
  status: string;
  running: boolean;
}

export interface WpbtAudit {
  disableWpbtExecution: boolean;
  hasRollback: boolean;
  detectedOemInjectors: OemInjectorItem[];
}

export interface StabilityEventItem {
  timestamp: string;
  provider: string;
  eventId: number;
  level: string;
  summary: string;
}

export interface StabilityEventRadar {
  windowDays: number;
  wheaErrorCount: number;
  nvlddmkmResetCount: number;
  gamingServicesErrorCount: number;
  recentEvents: StabilityEventItem[];
}

export interface MsiDeviceItem {
  deviceName: string;
  category: string;
  pnpInstanceId: string;
  msiSupported: boolean | null;
  recommended: boolean;
  hasRollback: boolean;
}

export interface MixedStorageAudit {
  nvmeCount: number;
  sataSsdCount: number;
  hddCount: number;
  hddSpindownAcSecs: number | null;
  hddSpindownHasRollback: boolean;
  trimEnabled: boolean | null;
  pagefileOnHdd: boolean;
  pagefileLocations: string[];
}

export interface StreamingGpuAudit {
  detectedStreamingApps: string[];
  detectedCoolerDisplays: string[];
  hagsEnabled: boolean | null;
  hagsHasRollback: boolean;
  hagsRecommendation: string;
  gpuName: string | null;
  gpuIdlePowerW: number | null;
  gpuPowerLimitW: number | null;
  gpuCoreClockMhz: number | null;
  gpuMemClockMhz: number | null;
  gpuTempC: number | null;
  gpuUtilPercent: number | null;
  multimonitorIdlePowerWarning: boolean;
  afterburnerDetected: boolean;
  afterburnerPowerPollingWarning: boolean;
  undervoltGuidance: string | null;
  syncGuidance: string;
}

export interface UsbControllerItem {
  name: string;
  manufacturer: string;
  status: string;
}

export interface UtilityGuardAudit {
  fileExtensionsVisible: boolean;
  iniModeHasRollback: boolean;
  clipboardServiceOk: boolean;
  gamePassServicesOk: boolean;
}

export interface BiosChecklistItem {
  title: string;
  targetSetting: string;
  statusHint: string;
  whyItMatters: string;
}

export interface ZenTimingFinding {
  severity: "optimal" | "warning" | "critical" | "info" | string;
  title: string;
  detail: string;
}

export interface ZenTimingsAnalysis {
  analyzedAt: string;
  mclkMhz: number | null;
  uclkMhz: number | null;
  fclkMhz: number | null;
  ratioMode: string;
  tcl: number | null;
  trcd: number | null;
  trp: number | null;
  tras: number | null;
  trc: number | null;
  trfc: number | null;
  trefi: number | null;
  vsocV: number | null;
  vddV: number | null;
  vddqV: number | null;
  gdm: string | null;
  powerDown: string | null;
  mcr: string | null;
  findings: ZenTimingFinding[];
}

export interface BiosAndRamLab {
  motherboardVendor: string;
  motherboardModel: string;
  biosVersion: string;
  biosDate: string;
  zenTimingsPath: string | null;
  savedZenAnalysis: ZenTimingsAnalysis | null;
  biosChecklist: BiosChecklistItem[];
}

export interface RoadmapStep {
  phase: string;
  id: string;
  title: string;
  status: "done" | "attention" | "optional" | string;
  detail: string;
  targetTab: string | null;
  actionLabel: string | null;
}

export interface ProLabScanReport {
  scannedAt: string;
  isAdmin: boolean;
  roadmapScorePercent: number;
  roadmapSteps: RoadmapStep[];
  wpbt: WpbtAudit;
  stability: StabilityEventRadar;
  msiDevices: MsiDeviceItem[];
  storage: MixedStorageAudit;
  streamingGpu: StreamingGpuAudit;
  usbControllers: UsbControllerItem[];
  utilityGuards: UtilityGuardAudit;
  biosRam: BiosAndRamLab;
}

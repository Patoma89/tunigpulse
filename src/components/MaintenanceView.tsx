import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  AlertOctagon,
  AlertTriangle,
  Archive,
  CheckCircle2,
  Cpu,
  DownloadCloud,
  ExternalLink,
  HardDrive,
  Info,
  Loader2,
  Lock,
  RefreshCw,
  ShieldAlert,
  Stethoscope,
  Terminal,
  Wrench,
} from "lucide-react";
import {
  backupThirdPartyDrivers,
  checkWindowsUpdateDrivers,
  openExternalUrl,
  openWindowsOptionalUpdates,
  relaunchAsAdmin,
  runWindowsRepair,
  scanCrashDoctor,
  scanInstalledDrivers,
} from "../lib/tauri";
import type {
  CrashDoctorReport,
  DriverAuditSummary,
  DriverBackupResult,
  RepairCommandResult,
  WindowsUpdateDriverItem,
} from "../types/system";

interface MaintenanceViewProps {
  isAdmin: boolean;
}

type MaintenanceSubTab = "crashes" | "drivers" | "repair";

export function MaintenanceView({ isAdmin }: MaintenanceViewProps) {
  const [subTab, setSubTab] = useState<MaintenanceSubTab>("crashes");

  // Crash Doctor state
  const [report, setReport] = useState<CrashDoctorReport | null>(null);
  const [scanning, setScanning] = useState(true);

  // Drivers Pro state
  const [driverAudit, setDriverAudit] = useState<DriverAuditSummary | null>(null);
  const [loadingDrivers, setLoadingDrivers] = useState(false);
  const [driversLoadedOnce, setDriversLoadedOnce] = useState(false);
  const [wuDrivers, setWuDrivers] = useState<WindowsUpdateDriverItem[] | null>(null);
  const [checkingWu, setCheckingWu] = useState(false);
  const [backingUpDrivers, setBackingUpDrivers] = useState(false);
  const [backupResult, setBackupResult] = useState<DriverBackupResult | null>(null);

  // Repair DISM/SFC state
  const [runningAction, setRunningAction] = useState<string | null>(null);
  const [repairResult, setRepairResult] = useState<RepairCommandResult | null>(null);

  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const loadDoctor = useCallback(async () => {
    setScanning(true);
    setErrorMsg(null);
    try {
      const res = await scanCrashDoctor();
      setReport(res);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setScanning(false);
    }
  }, []);

  const loadDrivers = useCallback(async () => {
    setLoadingDrivers(true);
    setErrorMsg(null);
    try {
      const res = await scanInstalledDrivers();
      setDriverAudit(res);
      setDriversLoadedOnce(true);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setLoadingDrivers(false);
    }
  }, []);

  useEffect(() => {
    void loadDoctor();
  }, [loadDoctor]);

  useEffect(() => {
    if (subTab === "drivers" && !driversLoadedOnce) {
      void loadDrivers();
    }
  }, [subTab, driversLoadedOnce, loadDrivers]);

  const handleCheckWuDrivers = async () => {
    if (checkingWu) return;
    setCheckingWu(true);
    setErrorMsg(null);
    try {
      const items = await checkWindowsUpdateDrivers();
      setWuDrivers(items);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setCheckingWu(false);
    }
  };

  const handleBackupDrivers = async () => {
    if (backingUpDrivers) return;
    setBackingUpDrivers(true);
    setErrorMsg(null);
    setBackupResult(null);
    try {
      const res = await backupThirdPartyDrivers();
      setBackupResult(res);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBackingUpDrivers(false);
    }
  };

  const handleRunRepair = async (action: "dism_check" | "dism_restore" | "sfc_scan") => {
    if (runningAction) return;
    setRunningAction(action);
    setErrorMsg(null);
    try {
      const res = await runWindowsRepair(action);
      setRepairResult(res);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setRunningAction(null);
    }
  };

  const statusBadge =
    report?.stabilityStatus === "Estable"
      ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
      : report?.stabilityStatus === "Atención"
      ? "bg-amber-500/15 text-amber-300 border-amber-500/30"
      : "bg-rose-500/15 text-rose-300 border-rose-500/30";

  return (
    <div className="space-y-6">
      {/* Subtabs */}
      <div className="flex flex-wrap items-center gap-2 border-b border-white/8 pb-3">
        {(
          [
            ["crashes", "Doctor de Crashes", Stethoscope],
            [
              "drivers",
              `Auditoría de Drivers${
                driverAudit && driverAudit.outdatedCount > 0
                  ? ` (${driverAudit.outdatedCount} viejos)`
                  : ""
              }`,
              Cpu,
            ],
            ["repair", "Reparador DISM / SFC", Wrench],
          ] as const
        ).map(([id, label, Icon]) => (
          <button
            key={id}
            onClick={() => setSubTab(id)}
            className={`px-4 py-2 rounded-xl text-xs font-semibold flex items-center gap-2 transition-colors cursor-pointer ${
              subTab === id
                ? "bg-cyan-500/20 text-cyan-200 border border-cyan-500/35"
                : "bg-white/5 text-zinc-400 hover:text-zinc-200 border border-white/5"
            }`}
          >
            <Icon className="w-4 h-4" />
            {label}
          </button>
        ))}
      </div>

      {errorMsg && (
        <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 px-4 py-3 text-xs text-rose-200">
          {errorMsg}
        </div>
      )}

      {/* SUBTAB 1: CRASH & STABILITY DOCTOR */}
      {subTab === "crashes" && (
        <section className="glass-panel rounded-2xl p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-start gap-3">
              <div className="p-2.5 rounded-xl bg-cyan-500/15 border border-cyan-500/25">
                <Stethoscope className="w-5 h-5 text-cyan-400" />
              </div>
              <div>
                <div className="flex items-center gap-2.5">
                  <h3 className="text-base font-bold text-white">
                    Doctor de Crashes, BSOD y Dispositivos (Últimos 14 días)
                  </h3>
                  {report && (
                    <span
                      className={`text-[11px] font-bold px-2.5 py-0.5 rounded-full border ${statusBadge}`}
                    >
                      {report.stabilityStatus}
                    </span>
                  )}
                </div>
                <p className="text-xs text-zinc-400 mt-0.5">
                  Analiza Event Log buscando reinicios de driver GPU (TDR), fallos WHEA de CPU/RAM, apagones Kernel-Power y errores en Administrador de Dispositivos.
                </p>
              </div>
            </div>

            <button
              disabled={scanning}
              onClick={() => void loadDoctor()}
              className="px-3 py-1.5 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${scanning ? "animate-spin" : ""}`} />
              Re-analizar
            </button>
          </div>

          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3 text-xs">
            <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3.5">
              <span className="text-zinc-400 block">Reinicios GPU (TDR 4101)</span>
              <strong
                className={`text-xl font-bold mt-1 block tabular-nums ${
                  (report?.gpuTdrCount ?? 0) > 0 ? "text-amber-300" : "text-emerald-300"
                }`}
              >
                {report ? report.gpuTdrCount : "—"}
              </strong>
            </div>
            <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3.5">
              <span className="text-zinc-400 block">Hardware WHEA (RAM/CPU)</span>
              <strong
                className={`text-xl font-bold mt-1 block tabular-nums ${
                  (report?.wheaCount ?? 0) > 0 ? "text-rose-400" : "text-emerald-300"
                }`}
              >
                {report ? report.wheaCount : "—"}
              </strong>
            </div>
            <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3.5">
              <span className="text-zinc-400 block">Apagones (Kernel-Power 41)</span>
              <strong
                className={`text-xl font-bold mt-1 block tabular-nums ${
                  (report?.kernelPowerCount ?? 0) > 0 ? "text-rose-400" : "text-emerald-300"
                }`}
              >
                {report ? report.kernelPowerCount : "—"}
              </strong>
            </div>
            <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3.5">
              <span className="text-zinc-400 block">Crashes de Apps / Juegos</span>
              <strong className="text-xl font-bold mt-1 block text-cyan-300 tabular-nums">
                {report ? report.appCrashCount : "—"}
              </strong>
            </div>
          </div>

          {scanning && !report ? (
            <div className="py-8 flex items-center justify-center gap-2 text-xs text-zinc-400">
              <Loader2 className="w-4 h-4 animate-spin text-cyan-400" />
              Analizando Visor de Eventos y dispositivos PnP...
            </div>
          ) : (
            <div className="space-y-4">
              {report && report.events.length === 0 ? (
                <div className="rounded-xl border border-emerald-500/25 bg-emerald-500/10 p-4 text-xs text-emerald-200 flex items-center gap-2">
                  <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                  No se registraron crashes de GPU, errores WHEA, Kernel-Power ni cierres críticos en los últimos 14 días.
                </div>
              ) : (
                <div className="space-y-2 max-h-[320px] overflow-y-auto pr-1">
                  {report?.events.map((ev, idx) => (
                    <div
                      key={`${ev.timestamp}-${idx}`}
                      className="rounded-xl bg-white/[0.02] border border-white/8 p-3.5 space-y-1.5 text-xs"
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <span className="font-bold text-white flex items-center gap-2">
                          {ev.severity === "critical" ? (
                            <AlertOctagon className="w-3.5 h-3.5 text-rose-400" />
                          ) : ev.severity === "warning" ? (
                            <AlertTriangle className="w-3.5 h-3.5 text-amber-400" />
                          ) : (
                            <Activity className="w-3.5 h-3.5 text-sky-400" />
                          )}
                          {ev.category}
                        </span>
                        <span className="font-mono text-[11px] text-zinc-500">
                          {ev.timestamp} · {ev.source}
                        </span>
                      </div>
                      <p className="text-zinc-200">{ev.summary}</p>
                      <p className="text-[11px] text-cyan-300/90">{ev.guidance}</p>
                    </div>
                  ))}
                </div>
              )}

              <div className="pt-2 border-t border-white/8 space-y-2">
                <h4 className="text-xs font-semibold text-zinc-300 flex items-center gap-1.5">
                  <Cpu className="w-3.5 h-3.5 text-violet-400" />
                  Administrador de Dispositivos (Drivers con advertencia)
                </h4>
                {report && report.brokenDevices.length === 0 ? (
                  <p className="text-xs text-emerald-300/90">
                    Todos los dispositivos tienen sus drivers funcionando correctamente (0 códigos de error).
                  </p>
                ) : (
                  <div className="space-y-1.5">
                    {report?.brokenDevices.map((dev, idx) => (
                      <div
                        key={`${dev.name}-${idx}`}
                        className={`rounded-xl px-3.5 py-2.5 text-xs border flex flex-wrap items-center justify-between gap-2 ${
                          dev.isManualDisable
                            ? "bg-white/[0.02] border-white/8 text-zinc-300"
                            : "bg-rose-500/10 border-rose-500/25 text-rose-200"
                        }`}
                      >
                        <div>
                          <span className="font-semibold text-white">{dev.name}</span>{" "}
                          <span className="text-[11px] text-zinc-400">({dev.pnpClass})</span>
                          <span className="block text-[11px] opacity-90">
                            {dev.errorDescription}
                          </span>
                        </div>
                        <span className="font-mono text-[11px] px-2 py-0.5 rounded bg-black/30">
                          Code {dev.errorCode}
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </div>
          )}
        </section>
      )}

      {/* SUBTAB 2: DRIVERS PRO */}
      {subTab === "drivers" && (
        <div className="space-y-5">
          <section className="glass-panel rounded-2xl p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-start gap-3">
                <div className="p-2.5 rounded-xl bg-cyan-500/15 border border-cyan-500/25">
                  <Cpu className="w-5 h-5 text-cyan-400" />
                </div>
                <div>
                  <h3 className="text-base font-bold text-white">
                    Auditoría Inteligente de Drivers & Windows Update Oficial
                  </h3>
                  <p className="text-xs text-zinc-400 mt-0.5">
                    Analiza GPU, Chipset, Red, Audio y Almacenamiento instalados, consulta drivers WHQL oficiales en Windows Update y respalda tus controladores antes de actualizar.
                  </p>
                </div>
              </div>

              <button
                disabled={loadingDrivers}
                onClick={() => void loadDrivers()}
                className="px-3 py-1.5 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
              >
                <RefreshCw className={`w-3.5 h-3.5 ${loadingDrivers ? "animate-spin" : ""}`} />
                Re-escanear
              </button>
            </div>

            {/* Summary Metrics */}
            <div className="grid grid-cols-2 lg:grid-cols-4 gap-3 text-xs">
              <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3.5">
                <span className="text-zinc-400 block">Drivers clave auditados</span>
                <strong className="text-xl font-bold mt-1 block text-white tabular-nums">
                  {driverAudit ? driverAudit.totalScanned : "—"}
                </strong>
              </div>
              <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3.5">
                <span className="text-zinc-400 block">Desactualizados</span>
                <strong
                  className={`text-xl font-bold mt-1 block tabular-nums ${
                    (driverAudit?.outdatedCount ?? 0) > 0 ? "text-rose-400" : "text-emerald-300"
                  }`}
                >
                  {driverAudit ? driverAudit.outdatedCount : "—"}
                </strong>
              </div>
              <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3.5">
                <span className="text-zinc-400 block">Envejecidos (revisar)</span>
                <strong
                  className={`text-xl font-bold mt-1 block tabular-nums ${
                    (driverAudit?.agingCount ?? 0) > 0 ? "text-amber-300" : "text-emerald-300"
                  }`}
                >
                  {driverAudit ? driverAudit.agingCount : "—"}
                </strong>
              </div>
              <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3.5">
                <span className="text-zinc-400 block">Pendientes Windows Update</span>
                <strong className="text-xl font-bold mt-1 block text-cyan-300 tabular-nums">
                  {wuDrivers === null ? "Sin consultar" : wuDrivers.length}
                </strong>
              </div>
            </div>

            {/* Action Buttons */}
            <div className="flex flex-wrap items-center gap-2.5 pt-1">
              <button
                disabled={checkingWu}
                onClick={() => void handleCheckWuDrivers()}
                className="px-4 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-50 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
              >
                {checkingWu ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : (
                  <DownloadCloud className="w-4 h-4" />
                )}
                {checkingWu
                  ? "Consultando Windows Update (15-40s)..."
                  : "Buscar drivers oficiales en Windows Update"}
              </button>

              <button
                onClick={() => void openWindowsOptionalUpdates()}
                className="px-3.5 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
              >
                <ExternalLink className="w-3.5 h-3.5 text-cyan-400" />
                Abrir Actualizaciones Opcionales
              </button>

              <button
                disabled={!isAdmin || backingUpDrivers}
                onClick={() => void handleBackupDrivers()}
                title={isAdmin ? "Exportar todos los drivers con pnputil" : "Requiere permisos de Administrador"}
                className="px-3.5 py-2 rounded-xl bg-emerald-500/15 hover:bg-emerald-500/25 disabled:opacity-45 text-emerald-200 text-xs font-semibold border border-emerald-500/30 flex items-center gap-1.5 cursor-pointer"
              >
                {!isAdmin ? (
                  <Lock className="w-3.5 h-3.5" />
                ) : backingUpDrivers ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Archive className="w-3.5 h-3.5" />
                )}
                {!isAdmin
                  ? "Respaldar Drivers (Requiere Admin)"
                  : backingUpDrivers
                  ? "Exportando con pnputil..."
                  : "Respaldar Drivers (pnputil)"}
              </button>
            </div>

            {backupResult && (
              <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 p-3.5 text-xs text-emerald-100 flex items-center gap-2">
                <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                <span>{backupResult.message}</span>
              </div>
            )}

            {/* Windows Update Driver Search Results */}
            {wuDrivers !== null && (
              <div className="rounded-xl border border-cyan-500/25 bg-cyan-500/[0.05] p-4 space-y-2.5 text-xs">
                <h4 className="font-bold text-white flex items-center gap-2">
                  <DownloadCloud className="w-4 h-4 text-cyan-400" />
                  Resultados Oficiales de Windows Update (WHQL)
                </h4>
                {wuDrivers.length === 0 ? (
                  <p className="text-emerald-300">
                    Windows Update no reporta drivers pendientes para tu equipo en este momento.
                  </p>
                ) : (
                  <div className="space-y-2">
                    {wuDrivers.map((item, idx) => (
                      <div
                        key={`${item.title}-${idx}`}
                        className="rounded-xl bg-black/25 border border-white/8 p-3 flex flex-wrap items-center justify-between gap-2"
                      >
                        <div>
                          <span className="font-bold text-white block">{item.title}</span>
                          <span className="text-[11px] text-zinc-400">
                            {item.driverClass} · {item.driverModel}
                            {item.driverVerDate ? ` · Fecha: ${item.driverVerDate}` : ""}
                          </span>
                        </div>
                        <div className="flex items-center gap-2">
                          <span className="text-[11px] font-mono text-zinc-300">
                            {item.sizeMb} MB
                          </span>
                          <span
                            className={`text-[10px] px-2 py-0.5 rounded font-semibold ${
                              item.isMandatory
                                ? "bg-amber-500/15 text-amber-300"
                                : "bg-cyan-500/15 text-cyan-300"
                            }`}
                          >
                            {item.isMandatory ? "Recomendado" : "Opcional WHQL"}
                          </span>
                        </div>
                      </div>
                    ))}
                    <p className="text-[11px] text-zinc-400">
                      Podés instalarlos de forma 100% segura usando el botón <strong>Abrir Actualizaciones Opcionales</strong> de arriba.
                    </p>
                  </div>
                )}
              </div>
            )}

            {/* Installed Key Drivers Table */}
            {loadingDrivers && !driverAudit ? (
              <div className="py-10 flex items-center justify-center gap-2 text-xs text-zinc-400">
                <Loader2 className="w-4 h-4 animate-spin text-cyan-400" />
                Escaneando controladores firmados instalados...
              </div>
            ) : (
              <div className="space-y-2 max-h-[460px] overflow-y-auto pr-1">
                {driverAudit?.drivers.map((drv, idx) => {
                  const badgeCls =
                    drv.status === "outdated"
                      ? "bg-rose-500/15 text-rose-300 border-rose-500/30"
                      : drv.status === "aging"
                      ? "bg-amber-500/15 text-amber-300 border-amber-500/30"
                      : drv.status === "optimal"
                      ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                      : "bg-zinc-500/15 text-zinc-300 border-zinc-500/30";
                  const badgeLabel =
                    drv.status === "outdated"
                      ? "Desactualizado"
                      : drv.status === "aging"
                      ? "Envejecido"
                      : drv.status === "optimal"
                      ? "Al día"
                      : "N/D";

                  return (
                    <div
                      key={`${drv.deviceName}-${drv.version}-${idx}`}
                      className="tp-list-item rounded-xl bg-white/[0.02] border border-white/8 p-3.5 flex flex-wrap items-center justify-between gap-3 text-xs"
                    >
                      <div className="min-w-0 space-y-1 flex-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-[10px] px-2 py-0.5 rounded bg-cyan-500/10 text-cyan-300 border border-cyan-500/20 font-semibold">
                            {drv.category}
                          </span>
                          <span className="font-bold text-white truncate">{drv.deviceName}</span>
                          <span className={`text-[10px] px-2 py-0.5 rounded-full border font-semibold ${badgeCls}`}>
                            {badgeLabel}
                          </span>
                        </div>
                        <p className="text-[11px] text-zinc-400">
                          Proveedor: <span className="text-zinc-200">{drv.provider}</span> · Versión:{" "}
                          <code className="text-cyan-300">{drv.version}</code> · Fecha:{" "}
                          <span className="text-zinc-200">{drv.driverDate}</span>
                          {drv.ageMonths !== null ? ` (${drv.ageMonths} meses)` : ""}
                        </p>
                        <p className="text-[11px] text-zinc-400">{drv.statusNote}</p>
                      </div>

                      {drv.vendorUrl && drv.vendorLabel && (
                        <button
                          onClick={() => void openExternalUrl(drv.vendorUrl!)}
                          className="px-3 py-1.5 rounded-lg bg-white/5 hover:bg-cyan-500/15 text-zinc-200 hover:text-cyan-200 border border-white/10 text-[11px] font-medium flex items-center gap-1.5 cursor-pointer shrink-0"
                        >
                          <ExternalLink className="w-3 h-3 text-cyan-400" />
                          Web oficial ({drv.vendorLabel})
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
            )}

            <div className="rounded-xl border border-sky-500/20 bg-sky-500/[0.05] p-3.5 flex items-start gap-2.5 text-xs text-sky-100/90">
              <Info className="w-4 h-4 text-sky-400 shrink-0 mt-0.5" />
              <div>
                <strong className="text-white">Cero alarmismo de "drivers de 2006":</strong> Windows fecha a propósito los drivers internos genéricos en <code className="text-cyan-300">2006-06-21</code>. TunigPulse los excluye automáticamente y nunca instala drivers de servidores terceros sin firma WHQL.
              </div>
            </div>
          </section>
        </div>
      )}

      {/* SUBTAB 3: OFFICIAL WINDOWS REPAIR (DISM + SFC) */}
      {subTab === "repair" && (
        <section className="glass-panel rounded-2xl p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-start gap-3">
              <div className="p-2.5 rounded-xl bg-emerald-500/15 border border-emerald-500/25">
                <Wrench className="w-5 h-5 text-emerald-400" />
              </div>
              <div>
                <h3 className="text-base font-bold text-white">
                  Reparador Oficial de Archivos de Windows (DISM & SFC)
                </h3>
                <p className="text-xs text-zinc-400 mt-0.5">
                  Verifica y repara archivos corruptos del sistema sin abrir CMD ni recordar comandos.
                </p>
              </div>
            </div>

            {!isAdmin && (
              <button
                onClick={() => void relaunchAsAdmin()}
                className="px-3.5 py-2 rounded-xl bg-amber-500 hover:bg-amber-400 text-slate-950 text-xs font-bold flex items-center gap-1.5 cursor-pointer"
              >
                <ShieldAlert className="w-4 h-4" />
                Reiniciar como Administrador
              </button>
            )}
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            {[
              {
                id: "dism_check" as const,
                title: "1. DISM CheckHealth",
                desc: "Chequeo rápido (~5s) para ver si la imagen de Windows tiene daños registrados.",
                btn: "Verificar Imagen",
              },
              {
                id: "dism_restore" as const,
                title: "2. DISM RestoreHealth",
                desc: "Repara la imagen base de Windows desde Windows Update si CheckHealth detectó errores.",
                btn: "Reparar Imagen",
              },
              {
                id: "sfc_scan" as const,
                title: "3. SFC /scannow",
                desc: "Escanea y reemplaza archivos protegidos de Windows dañados (puede tardar 2-5 min).",
                btn: "Ejecutar SFC",
              },
            ].map((tool) => {
              const busy = runningAction === tool.id;
              return (
                <div
                  key={tool.id}
                  className="rounded-xl bg-white/[0.02] border border-white/8 p-4 flex flex-col justify-between gap-3"
                >
                  <div className="space-y-1">
                    <span className="text-sm font-bold text-white flex items-center gap-1.5">
                      <HardDrive className="w-3.5 h-3.5 text-cyan-400" />
                      {tool.title}
                    </span>
                    <p className="text-xs text-zinc-400 leading-relaxed">{tool.desc}</p>
                  </div>

                  <button
                    disabled={!isAdmin || runningAction !== null}
                    onClick={() => void handleRunRepair(tool.id)}
                    className="w-full py-2 rounded-xl bg-cyan-500/20 hover:bg-cyan-500/30 disabled:opacity-40 text-cyan-200 text-xs font-bold border border-cyan-500/30 flex items-center justify-center gap-2 cursor-pointer"
                  >
                    {!isAdmin ? (
                      <>
                        <Lock className="w-3.5 h-3.5" />
                        Requiere Admin
                      </>
                    ) : busy ? (
                      <>
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        Ejecutando...
                      </>
                    ) : (
                      tool.btn
                    )}
                  </button>
                </div>
              );
            })}
          </div>

          {repairResult && (
            <div className="rounded-xl bg-[#070a0f] border border-white/10 p-4 space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                <span className="font-bold text-white flex items-center gap-1.5">
                  <Terminal className="w-4 h-4 text-emerald-400" />
                  Resultado ({repairResult.action}) · {repairResult.durationSecs}s · Código{" "}
                  {repairResult.exitCode}
                </span>
                <span
                  className={`px-2 py-0.5 rounded font-semibold ${
                    repairResult.success
                      ? "bg-emerald-500/15 text-emerald-300"
                      : "bg-rose-500/15 text-rose-300"
                  }`}
                >
                  {repairResult.success ? "Completado" : "Error"}
                </span>
              </div>
              <pre className="text-[11px] text-zinc-300 font-mono whitespace-pre-wrap max-h-56 overflow-y-auto leading-relaxed">
                {repairResult.outputLog || repairResult.summary}
              </pre>
            </div>
          )}
        </section>
      )}
    </div>
  );
}

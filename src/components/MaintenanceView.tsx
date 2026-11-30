import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  AlertOctagon,
  AlertTriangle,
  CheckCircle2,
  Cpu,
  HardDrive,
  Loader2,
  Lock,
  RefreshCw,
  ShieldAlert,
  Stethoscope,
  Terminal,
  Wrench,
} from "lucide-react";
import {
  relaunchAsAdmin,
  runWindowsRepair,
  scanCrashDoctor,
} from "../lib/tauri";
import type { CrashDoctorReport, RepairCommandResult } from "../types/system";

interface MaintenanceViewProps {
  isAdmin: boolean;
}

export function MaintenanceView({ isAdmin }: MaintenanceViewProps) {
  const [report, setReport] = useState<CrashDoctorReport | null>(null);
  const [scanning, setScanning] = useState(true);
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

  useEffect(() => {
    void loadDoctor();
  }, [loadDoctor]);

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
      {errorMsg && (
        <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 px-4 py-3 text-xs text-rose-200">
          {errorMsg}
        </div>
      )}

      {/* CRASH & STABILITY DOCTOR */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-start gap-3">
            <div className="p-2.5 rounded-xl bg-cyan-500/15 border border-cyan-500/25">
              <Stethoscope className="w-5 h-5 text-cyan-400" />
            </div>
            <div>
              <div className="flex items-center gap-2.5">
                <h3 className="text-base font-bold text-white">
                  Doctor de Crashes, BSOD y Drivers (Últimos 14 días)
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

        {/* 4 Summary Pills */}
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
            {/* Detected Crash Events */}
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

            {/* Device Manager PnP Errors */}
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

      {/* OFFICIAL WINDOWS REPAIR (DISM + SFC) */}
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
    </div>
  );
}

import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  FolderOpen,
  FolderSearch,
  HardDrive,
  Info,
  Loader2,
  Lock,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Trash2,
  Wrench,
} from "lucide-react";
import {
  getQuickRadarPaths,
  moveToRecycleBin,
  revealInExplorer,
  runCleanup,
  runDismCleanup,
  scanCleaner,
  scanSpaceRadar,
} from "../lib/tauri";
import type {
  CleanExecutionResult,
  CleanScanSummary,
  DismCleanupResult,
  QuickRadarPath,
  SpaceRadarResult,
} from "../types/system";

interface CleanerViewProps {
  isAdmin: boolean;
  onAfterCleanup?: () => void;
}

type CleanerSubTab = "tier1" | "tier2" | "radar";

function formatSizeMb(mb: number): string {
  if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`;
  return `${mb.toFixed(1)} MB`;
}

export function CleanerView({ isAdmin, onAfterCleanup }: CleanerViewProps) {
  const [subTab, setSubTab] = useState<CleanerSubTab>("tier1");
  const [scan, setScan] = useState<CleanScanSummary | null>(null);
  const [scanning, setScanning] = useState<boolean>(true);
  const [selectedIds, setSelectedIds] = useState<Record<string, boolean>>({});
  const [cleaning, setCleaning] = useState<boolean>(false);
  const [lastResult, setLastResult] = useState<CleanExecutionResult | null>(null);
  const [sessionFreedMb, setSessionFreedMb] = useState<number>(0);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Tier 2 states
  const [runningAdvId, setRunningAdvId] = useState<string | null>(null);
  const [runningDism, setRunningDism] = useState<boolean>(false);
  const [dismResult, setDismResult] = useState<DismCleanupResult | null>(null);

  // Radar states
  const [quickPaths, setQuickPaths] = useState<QuickRadarPath[]>([]);
  const [radarPath, setRadarPath] = useState<string>("");
  const [minSizeMb, setMinSizeMb] = useState<number>(100);
  const [radarScanning, setRadarScanning] = useState<boolean>(false);
  const [radarResult, setRadarResult] = useState<SpaceRadarResult | null>(null);
  const [confirmTrashPath, setConfirmTrashPath] = useState<string | null>(null);
  const [deletingPath, setDeletingPath] = useState<string | null>(null);

  const loadScan = useCallback(async () => {
    setScanning(true);
    setErrorMsg(null);
    try {
      const res = await scanCleaner();
      setScan(res);
      const defaults: Record<string, boolean> = {};
      for (const t of res.routineTargets) {
        defaults[t.id] = t.defaultSelected && !t.blockedReason;
      }
      setSelectedIds(defaults);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setScanning(false);
    }
  }, []);

  useEffect(() => {
    void loadScan();
    void getQuickRadarPaths()
      .then((paths) => {
        setQuickPaths(paths);
        if (paths.length > 0) setRadarPath(paths[0][1]);
      })
      .catch(() => {});
  }, [loadScan]);

  const toggleTarget = (id: string, blocked: boolean) => {
    if (blocked) return;
    setSelectedIds((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const { selectedRoutineTargets, selectedRoutineMb } = useMemo(() => {
    const targets: NonNullable<CleanScanSummary["routineTargets"]> = [];
    let totalMb = 0;
    if (scan) {
      for (const t of scan.routineTargets) {
        if (selectedIds[t.id] && !t.blockedReason) {
          targets.push(t);
          totalMb += t.sizeMb;
        }
      }
    }
    return { selectedRoutineTargets: targets, selectedRoutineMb: totalMb };
  }, [scan, selectedIds]);

  const handleRunTier1 = async () => {
    const ids = selectedRoutineTargets.map((t) => t.id);
    if (ids.length === 0) return;
    setCleaning(true);
    setErrorMsg(null);
    try {
      const execRes = await runCleanup(ids);
      setLastResult(execRes);
      setSessionFreedMb((prev) => prev + execRes.totalFreedMb);
      await loadScan();
      onAfterCleanup?.();
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setCleaning(false);
    }
  };

  const handleRunAdvancedTarget = async (id: string) => {
    setRunningAdvId(id);
    setErrorMsg(null);
    try {
      const execRes = await runCleanup([id]);
      setLastResult(execRes);
      setSessionFreedMb((prev) => prev + execRes.totalFreedMb);
      await loadScan();
      onAfterCleanup?.();
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setRunningAdvId(null);
    }
  };

  const handleRunDism = async () => {
    setRunningDism(true);
    setErrorMsg(null);
    try {
      const res = await runDismCleanup();
      setDismResult(res);
      if (res.freedEstimateMb > 0) {
        setSessionFreedMb((prev) => prev + res.freedEstimateMb);
        onAfterCleanup?.();
      }
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setRunningDism(false);
    }
  };

  const handleScanRadar = async (overridePath?: string) => {
    const targetPath = overridePath ?? radarPath;
    if (!targetPath) return;
    setRadarScanning(true);
    setErrorMsg(null);
    setConfirmTrashPath(null);
    try {
      const res = await scanSpaceRadar(targetPath, minSizeMb);
      setRadarResult(res);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setRadarScanning(false);
    }
  };

  const handleTrashFile = async (filePath: string, sizeMb: number) => {
    setDeletingPath(filePath);
    setErrorMsg(null);
    try {
      await moveToRecycleBin(filePath);
      setConfirmTrashPath(null);
      setSessionFreedMb((prev) => prev + sizeMb);
      setRadarResult((prev) =>
        prev
          ? {
              ...prev,
              topFiles: prev.topFiles.filter((f) => f.path !== filePath),
            }
          : null
      );
      onAfterCleanup?.();
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setDeletingPath(null);
    }
  };

  const maxFolderBytes = radarResult?.topFolders[0]?.sizeBytes ?? 1;

  return (
    <div className="space-y-6">
      {/* Top Summary Cards */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
        <div className="glass-panel rounded-2xl p-4 flex items-center justify-between">
          <div>
            <span className="text-xs text-zinc-400">Recuperable Seguro (Nivel 1)</span>
            <p className="text-2xl font-bold text-emerald-300 mt-1 tabular-nums">
              {scan ? formatSizeMb(scan.totalRoutineMb) : "..."}
            </p>
          </div>
          <div className="p-2.5 rounded-xl bg-emerald-500/15 border border-emerald-500/25">
            <ShieldCheck className="w-5 h-5 text-emerald-400" />
          </div>
        </div>

        <div className="glass-panel rounded-2xl p-4 flex items-center justify-between">
          <div>
            <span className="text-xs text-zinc-400">Mantenimiento Avanzado (Nivel 2)</span>
            <p className="text-2xl font-bold text-amber-300 mt-1 tabular-nums">
              {scan ? formatSizeMb(scan.totalAdvancedMb) : "..."}
            </p>
          </div>
          <div className="p-2.5 rounded-xl bg-amber-500/15 border border-amber-500/25">
            <Wrench className="w-5 h-5 text-amber-400" />
          </div>
        </div>

        <div className="glass-panel rounded-2xl p-4 flex items-center justify-between">
          <div>
            <span className="text-xs text-zinc-400">Liberado en esta sesión</span>
            <p className="text-2xl font-bold text-cyan-300 mt-1 tabular-nums">
              {formatSizeMb(sessionFreedMb)}
            </p>
          </div>
          <button
            disabled={scanning}
            onClick={() => void loadScan()}
            className="px-3 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-xs text-zinc-200 border border-white/10 flex items-center gap-1.5 cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${scanning ? "animate-spin" : ""}`} />
            Re-escanear
          </button>
        </div>
      </div>

      {/* Sub-navigation */}
      <div className="flex flex-wrap items-center gap-2 border-b border-white/8 pb-3">
        {(
          [
            ["tier1", "Nivel 1 · Limpieza Segura", ShieldCheck],
            ["tier2", "Nivel 2 · Mantenimiento Avanzado", Wrench],
            ["radar", "Radar de Gigas (Mini-WizTree)", FolderSearch],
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

      {lastResult && (
        <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 text-xs text-emerald-200 flex flex-wrap items-center justify-between gap-2">
          <span className="flex items-center gap-2 font-medium">
            <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
            Limpieza completada: se liberaron{" "}
            <strong className="text-white">{formatSizeMb(lastResult.totalFreedMb)}</strong> (
            {lastResult.totalDeletedFiles} archivos eliminados
            {lastResult.totalSkippedLocked > 0
              ? `, ${lastResult.totalSkippedLocked} en uso omitidos sin riesgo`
              : ""}
            ).
          </span>
          <button
            onClick={() => setLastResult(null)}
            className="text-emerald-300/80 hover:text-white underline cursor-pointer"
          >
            Ocultar
          </button>
        </div>
      )}

      {/* SUBTAB 1: TIER 1 SAFE CLEANUP */}
      {subTab === "tier1" && (
        <div className="space-y-4">
          <div className="glass-panel rounded-2xl p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="text-base font-semibold text-white">
                  Objetivos Seguros de Limpieza Rutinaria
                </h3>
                <p className="text-xs text-zinc-400 mt-0.5">
                  No cierra sesiones (Discord/Spotify/Navegadores) ni borra cachés que causen tirones en juegos.
                </p>
              </div>
              <button
                disabled={cleaning || scanning || selectedRoutineTargets.length === 0}
                onClick={() => void handleRunTier1()}
                className="px-4 py-2.5 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-45 text-slate-950 text-xs font-bold flex items-center gap-2 transition-colors cursor-pointer"
              >
                {cleaning ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : (
                  <Sparkles className="w-4 h-4" />
                )}
                {cleaning
                  ? "Limpiando..."
                  : `Limpiar seleccionados (${formatSizeMb(selectedRoutineMb)})`}
              </button>
            </div>

            {scanning && !scan ? (
              <div className="py-10 flex items-center justify-center gap-2 text-sm text-zinc-400">
                <Loader2 className="w-4 h-4 animate-spin text-cyan-400" />
                Calculando espacio recuperable...
              </div>
            ) : (
              <div className="space-y-2.5">
                {scan?.routineTargets.map((target) => {
                  const checked = !!selectedIds[target.id] && !target.blockedReason;
                  const blocked = !!target.blockedReason;
                  return (
                    <div
                      key={target.id}
                      onClick={() => toggleTarget(target.id, blocked)}
                      className={`rounded-xl p-4 border transition-all ${
                        blocked
                          ? "bg-rose-950/20 border-rose-500/25 opacity-75 cursor-not-allowed"
                          : checked
                          ? "bg-cyan-500/[0.06] border-cyan-500/30 cursor-pointer"
                          : "bg-white/[0.02] border-white/8 hover:border-white/15 cursor-pointer"
                      }`}
                    >
                      <div className="flex items-start justify-between gap-4">
                        <div className="flex items-start gap-3 min-w-0">
                          <input
                            type="checkbox"
                            checked={checked}
                            disabled={blocked}
                            onChange={() => {}}
                            className="mt-1 accent-cyan-400 w-4 h-4 cursor-pointer"
                          />
                          <div className="min-w-0 space-y-1">
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="text-sm font-semibold text-white">
                                {target.name}
                              </span>
                              <span className="text-[10px] px-2 py-0.5 rounded-md bg-white/5 text-zinc-400 border border-white/10">
                                {target.category}
                              </span>
                            </div>
                            <p className="text-xs text-zinc-300">{target.description}</p>
                            <p className="text-[11px] text-emerald-300/90 flex items-center gap-1.5">
                              <ShieldCheck className="w-3.5 h-3.5 shrink-0" />
                              {target.safetyNote}
                            </p>
                            {target.warningNote && (
                              <p className="text-[11px] text-amber-300 flex items-center gap-1.5">
                                <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                                {target.warningNote}
                              </p>
                            )}
                            {target.blockedReason && (
                              <p className="text-[11px] text-rose-300 flex items-center gap-1.5">
                                <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                                {target.blockedReason}
                              </p>
                            )}
                          </div>
                        </div>

                        <div className="text-right shrink-0">
                          <span className="text-sm font-bold text-white tabular-nums block">
                            {formatSizeMb(target.sizeMb)}
                          </span>
                          <span className="text-[11px] text-zinc-500 tabular-nums">
                            {target.fileCount} archivos
                          </span>
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          <div className="rounded-2xl border border-sky-500/20 bg-sky-500/[0.05] p-4 flex items-start gap-3 text-xs text-sky-100/90">
            <Info className="w-4 h-4 text-sky-400 shrink-0 mt-0.5" />
            <div>
              <strong className="text-white">Por qué TunigPulse NO limpia Prefetch ni el Registro:</strong>{" "}
              En SSD modernos borrar <code className="text-cyan-300">C:\Windows\Prefetch</code> hace que las aplicaciones tarden más en abrir durante los días siguientes, y los "limpiadores de registro" no mejoran el rendimiento pero sí pueden romper programas instalados.
            </div>
          </div>
        </div>
      )}

      {/* SUBTAB 2: TIER 2 ADVANCED MAINTENANCE */}
      {subTab === "tier2" && (
        <div className="space-y-4">
          <div className="rounded-2xl border border-amber-500/25 bg-amber-500/[0.06] p-4 flex items-start gap-3 text-xs text-amber-100">
            <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
            <div>
              <strong className="text-amber-300">Mantenimiento Correctivo (Solo bajo demanda):</strong>{" "}
              Estas acciones no forman parte de la limpieza diaria porque pueden requerir recompilar cachés o tomar varios minutos. Usalas solo cuando corresponda.
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4">
            {scan?.advancedTargets.map((target) => (
              <div key={target.id} className="glass-panel rounded-2xl p-5 space-y-3">
                <div className="flex flex-wrap items-start justify-between gap-4">
                  <div className="space-y-1 max-w-2xl">
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-bold text-white">{target.name}</span>
                      <span className="text-[10px] px-2 py-0.5 rounded-md bg-amber-500/15 text-amber-300 border border-amber-500/25">
                        {target.category}
                      </span>
                    </div>
                    <p className="text-xs text-zinc-300">{target.description}</p>
                    <p className="text-[11px] text-zinc-400">{target.safetyNote}</p>
                    {target.warningNote && (
                      <p className="text-xs text-amber-300 bg-amber-500/10 border border-amber-500/20 rounded-lg px-3 py-2 mt-2">
                        {target.warningNote}
                      </p>
                    )}
                  </div>

                  <div className="flex flex-col items-end gap-2 shrink-0">
                    <span className="text-lg font-bold text-white tabular-nums">
                      {formatSizeMb(target.sizeMb)}
                    </span>
                    <button
                      disabled={runningAdvId !== null || target.sizeBytes === 0}
                      onClick={() => void handleRunAdvancedTarget(target.id)}
                      className="px-3.5 py-2 rounded-xl bg-amber-500 hover:bg-amber-400 disabled:opacity-40 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
                    >
                      {runningAdvId === target.id ? (
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      ) : (
                        <Trash2 className="w-3.5 h-3.5" />
                      )}
                      {runningAdvId === target.id ? "Ejecutando..." : "Ejecutar ahora"}
                    </button>
                  </div>
                </div>

                {target.id === "steam_common_redist" && scan.steamRedists.length > 0 && (
                  <div className="pt-2 border-t border-white/8 space-y-1.5">
                    <span className="text-[11px] text-zinc-400 font-medium block">
                      Instaladores detectados ({scan.steamRedists.length}):
                    </span>
                    <div className="max-h-40 overflow-y-auto space-y-1 pr-1">
                      {scan.steamRedists.map((item, idx) => (
                        <div
                          key={`${item.folderPath}-${idx}`}
                          className="flex items-center justify-between text-xs px-3 py-1.5 rounded-lg bg-white/[0.02] border border-white/5"
                        >
                          <span className="text-zinc-200 truncate">
                            {item.gameName}{" "}
                            <span className="text-zinc-500 font-mono text-[11px]">
                              ({item.folderPath})
                            </span>
                          </span>
                          <span className="text-amber-300 font-mono shrink-0 ml-2">
                            {formatSizeMb(item.sizeMb)}
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                )}
              </div>
            ))}

            {/* DISM Component Store Cleanup */}
            <div className="glass-panel rounded-2xl p-5 space-y-3">
              <div className="flex flex-wrap items-start justify-between gap-4">
                <div className="space-y-1 max-w-2xl">
                  <div className="flex items-center gap-2">
                    <span className="text-sm font-bold text-white">
                      Limpieza de Almacén de Componentes (WinSxS / DISM)
                    </span>
                    <span className="text-[10px] px-2 py-0.5 rounded-md bg-cyan-500/15 text-cyan-300 border border-cyan-500/25">
                      Sistema Oficial
                    </span>
                  </div>
                  <p className="text-xs text-zinc-300">
                    Ejecuta <code className="text-cyan-300">DISM /Online /Cleanup-Image /StartComponentCleanup</code> para eliminar versiones viejas y reemplazadas de actualizaciones de Windows.
                  </p>
                  <p className="text-[11px] text-zinc-400">
                    Puede demorar entre 1 y 5 minutos según la velocidad del SSD.
                  </p>
                </div>

                <button
                  disabled={!isAdmin || runningDism}
                  onClick={() => void handleRunDism()}
                  title={isAdmin ? "Ejecutar limpieza WinSxS" : "Requiere permisos de Administrador"}
                  className="px-4 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-45 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer shrink-0"
                >
                  {!isAdmin ? (
                    <Lock className="w-4 h-4" />
                  ) : runningDism ? (
                    <Loader2 className="w-4 h-4 animate-spin" />
                  ) : (
                    <HardDrive className="w-4 h-4" />
                  )}
                  {!isAdmin
                    ? "Requiere Admin"
                    : runningDism
                    ? "Ejecutando DISM..."
                    : "Ejecutar DISM Cleanup"}
                </button>
              </div>

              {dismResult && (
                <div
                  className={`rounded-xl px-3.5 py-2.5 text-xs border ${
                    dismResult.success
                      ? "bg-emerald-500/10 border-emerald-500/25 text-emerald-200"
                      : "bg-amber-500/10 border-amber-500/25 text-amber-200"
                  }`}
                >
                  {dismResult.summary}
                  {dismResult.freedEstimateMb > 0
                    ? ` · Espacio recuperado en C: ~${formatSizeMb(dismResult.freedEstimateMb)}`
                    : ""}
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* SUBTAB 3: SPACE RADAR (MINI-WIZTREE) */}
      {subTab === "radar" && (
        <div className="space-y-4">
          <div className="glass-panel rounded-2xl p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="text-base font-semibold text-white">
                  Radar de Gigas (Buscador de Archivos y Carpetas Pesadas)
                </h3>
                <p className="text-xs text-zinc-400 mt-0.5">
                  Detecta ISOs olvidados, videos, comprimidos o carpetas gigantes. Los archivos eliminados van siempre a la Papelera.
                </p>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {quickPaths.map(([label, path]) => (
                <button
                  key={path}
                  onClick={() => {
                    setRadarPath(path);
                    void handleScanRadar(path);
                  }}
                  className={`px-3 py-1.5 rounded-lg text-xs font-medium border transition-colors cursor-pointer ${
                    radarPath === path
                      ? "bg-cyan-500/20 text-cyan-200 border-cyan-500/35"
                      : "bg-white/5 text-zinc-300 hover:bg-white/10 border-white/8"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>

            <div className="flex flex-wrap items-center gap-2.5">
              <input
                type="text"
                value={radarPath}
                onChange={(e) => setRadarPath(e.target.value)}
                placeholder="Ruta a analizar..."
                className="flex-1 min-w-[240px] px-3.5 py-2 rounded-xl bg-[#090c12] border border-white/10 text-xs text-white font-mono focus:outline-none focus:border-cyan-500/50"
              />
              <select
                value={minSizeMb}
                onChange={(e) => setMinSizeMb(Number(e.target.value))}
                className="px-3 py-2 rounded-xl bg-[#090c12] border border-white/10 text-xs text-zinc-200 focus:outline-none"
              >
                <option value={50}>Archivos &gt;= 50 MB</option>
                <option value={100}>Archivos &gt;= 100 MB</option>
                <option value={250}>Archivos &gt;= 250 MB</option>
                <option value={1024}>Archivos &gt;= 1 GB</option>
              </select>
              <button
                disabled={radarScanning || !radarPath}
                onClick={() => void handleScanRadar()}
                className="px-4 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-50 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
              >
                {radarScanning ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : (
                  <FolderSearch className="w-4 h-4" />
                )}
                {radarScanning ? "Escaneando..." : "Escanear Ruta"}
              </button>
            </div>
          </div>

          {radarResult && (
            <div className="grid grid-cols-1 xl:grid-cols-3 gap-4">
              {/* Top Folders */}
              <div className="glass-panel rounded-2xl p-5 space-y-3">
                <div className="flex items-center justify-between">
                  <h4 className="text-sm font-semibold text-white">
                    Top Carpetas Pesadas
                  </h4>
                  <span className="text-[11px] text-zinc-400">
                    {radarResult.totalScannedGb} GB en {radarResult.durationMs} ms
                  </span>
                </div>

                {radarResult.topFolders.length === 0 ? (
                  <p className="text-xs text-zinc-500 py-4">
                    Sin subcarpetas relevantes en esta ruta.
                  </p>
                ) : (
                  <div className="space-y-2.5">
                    {radarResult.topFolders.map((folder) => {
                      const pct = Math.max(
                        4,
                        Math.round((folder.sizeBytes / maxFolderBytes) * 100)
                      );
                      return (
                        <div key={folder.path} className="space-y-1 text-xs">
                          <div className="flex items-center justify-between gap-2">
                            <span className="text-zinc-200 truncate font-medium">
                              {folder.name}
                            </span>
                            <span className="text-cyan-300 font-mono shrink-0">
                              {formatSizeMb(folder.sizeMb)}
                            </span>
                          </div>
                          <div className="h-1.5 rounded-full bg-zinc-800 overflow-hidden">
                            <div
                              className="h-full bg-gradient-to-r from-cyan-500 to-emerald-400 rounded-full"
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>

              {/* Top Large Files */}
              <div className="glass-panel rounded-2xl p-5 space-y-3 xl:col-span-2">
                <div className="flex items-center justify-between">
                  <h4 className="text-sm font-semibold text-white">
                    Top Archivos Más Grandes (&gt;= {minSizeMb} MB)
                  </h4>
                  <span className="text-[11px] text-zinc-400">
                    {radarResult.scannedFiles.toLocaleString()} archivos revisados
                  </span>
                </div>

                {radarResult.topFiles.length === 0 ? (
                  <p className="text-xs text-zinc-400 py-8 text-center border border-dashed border-white/10 rounded-xl">
                    No se encontraron archivos de más de {minSizeMb} MB en esta carpeta.
                  </p>
                ) : (
                  <div className="space-y-2 max-h-[460px] overflow-y-auto pr-1">
                    {radarResult.topFiles.map((file) => {
                      const isConfirming = confirmTrashPath === file.path;
                      const isDeleting = deletingPath === file.path;
                      return (
                        <div
                          key={file.path}
                          className="tp-list-item rounded-xl bg-white/[0.02] border border-white/8 p-3 flex flex-wrap items-center justify-between gap-3 text-xs"
                        >
                          <div className="min-w-0 flex-1">
                            <div className="flex items-center gap-2">
                              <span className="font-semibold text-white truncate">
                                {file.name}
                              </span>
                              <span className="text-[10px] px-2 py-0.5 rounded bg-white/5 text-zinc-400 border border-white/10 shrink-0">
                                {file.category}
                              </span>
                            </div>
                            <p className="text-[11px] text-zinc-500 font-mono truncate mt-0.5">
                              {file.path} · {file.modifiedAt}
                            </p>
                          </div>

                          <div className="flex items-center gap-2 shrink-0">
                            <span className="font-mono font-bold text-cyan-300 mr-1">
                              {formatSizeMb(file.sizeMb)}
                            </span>
                            <button
                              onClick={() => void revealInExplorer(file.path)}
                              title="Mostrar en el Explorador"
                              className="p-1.5 rounded-lg bg-white/5 hover:bg-white/10 text-zinc-300 border border-white/8 cursor-pointer"
                            >
                              <FolderOpen className="w-3.5 h-3.5" />
                            </button>

                            {isConfirming ? (
                              <div className="flex items-center gap-1">
                                <button
                                  disabled={isDeleting}
                                  onClick={() => void handleTrashFile(file.path, file.sizeMb)}
                                  className="px-2.5 py-1 rounded-lg bg-rose-500 hover:bg-rose-400 text-white font-semibold cursor-pointer"
                                >
                                  {isDeleting ? "..." : "Confirmar Papelera"}
                                </button>
                                <button
                                  onClick={() => setConfirmTrashPath(null)}
                                  className="px-2 py-1 rounded-lg bg-white/5 text-zinc-400 hover:text-white cursor-pointer"
                                >
                                  No
                                </button>
                              </div>
                            ) : (
                              <button
                                onClick={() => setConfirmTrashPath(file.path)}
                                title="Enviar a la Papelera"
                                className="px-2.5 py-1.5 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 text-rose-300 border border-rose-500/25 flex items-center gap-1 cursor-pointer"
                              >
                                <Trash2 className="w-3.5 h-3.5" />
                                Papelera
                              </button>
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

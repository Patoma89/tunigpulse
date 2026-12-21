import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowUpCircle,
  CheckCircle2,
  Cpu,
  Download,
  Loader2,
  Lock,
  PackageCheck,
  PackagePlus,
  PackageX,
  RefreshCw,
  Shield,
  ShieldCheck,
} from "lucide-react";
import {
  installEssentialApps,
  listEssentialApps,
  listWingetUpgrades,
  removeBloatPackages,
  runWingetUpgrade,
  scanDebloat,
  setAntiReinstallPolicy,
} from "../lib/tauri";
import type {
  DebloatActionResult,
  DebloatScanState,
  EssentialAppItem,
  EssentialInstallResult,
  WingetUpgradeItem,
  WingetUpgradeResult,
} from "../types/system";

type SubTab = "debloat" | "oem" | "winget" | "kit";

const DEFAULT_ESSENTIAL_IDS = new Set([
  "Discord.Discord",
  "7zip.7zip",
  "Microsoft.VCRedist.2015+.x64",
]);

const RED_LIST_BADGES = [
  "Microsoft Store",
  "winget / AppInstaller",
  "WebView2 Runtime",
  "Xbox Game Bar & GamingServices",
  "Codecs (AV1/VP9/HEVC) & VCLibs",
];

export function DebloatView() {
  const [subTab, setSubTab] = useState<SubTab>("debloat");
  const [scan, setScan] = useState<DebloatScanState | null>(null);
  const [loading, setLoading] = useState(true);
  const [selectedIds, setSelectedIds] = useState<Record<string, boolean>>({});
  const [removing, setRemoving] = useState(false);
  const [togglingPolicy, setTogglingPolicy] = useState(false);
  const [debloatRes, setDebloatRes] = useState<DebloatActionResult | null>(null);

  // Winget updater state
  const [upgrades, setUpgrades] = useState<WingetUpgradeItem[]>([]);
  const [loadingUpgrades, setLoadingUpgrades] = useState(false);
  const [upgradesLoadedOnce, setUpgradesLoadedOnce] = useState(false);
  const [selectedUpgrades, setSelectedUpgrades] = useState<Record<string, boolean>>({});
  const [upgrading, setUpgrading] = useState(false);
  const [upgradeResult, setUpgradeResult] = useState<WingetUpgradeResult | null>(null);

  // Kit PC Nueva state
  const [essentials, setEssentials] = useState<EssentialAppItem[]>([]);
  const [loadingEssentials, setLoadingEssentials] = useState(false);
  const [essentialsLoadedOnce, setEssentialsLoadedOnce] = useState(false);
  const [selectedEssentials, setSelectedEssentials] = useState<Record<string, boolean>>({});
  const [installingEssentials, setInstallingEssentials] = useState(false);
  const [essentialResult, setEssentialResult] = useState<EssentialInstallResult | null>(null);

  const [feedback, setFeedback] = useState<{ ok: boolean; msg: string } | null>(null);

  const loadDebloat = useCallback(async () => {
    setLoading(true);
    try {
      const res = await scanDebloat();
      setScan(res);
      const defaults: Record<string, boolean> = {};
      for (const item of res.safeItems) {
        if (item.installed) defaults[item.id] = true;
      }
      setSelectedIds(defaults);
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setLoading(false);
    }
  }, []);

  const loadWinget = useCallback(async () => {
    setLoadingUpgrades(true);
    setFeedback(null);
    try {
      const list = await listWingetUpgrades();
      setUpgrades(list);
      setUpgradesLoadedOnce(true);
      const sel: Record<string, boolean> = {};
      for (const u of list) sel[u.id] = true;
      setSelectedUpgrades(sel);
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setLoadingUpgrades(false);
    }
  }, []);

  const loadEssentials = useCallback(async () => {
    setLoadingEssentials(true);
    setFeedback(null);
    try {
      const list = await listEssentialApps();
      setEssentials(list);
      setEssentialsLoadedOnce(true);
      const sel: Record<string, boolean> = {};
      for (const app of list) {
        if (!app.installed && DEFAULT_ESSENTIAL_IDS.has(app.wingetId)) {
          sel[app.wingetId] = true;
        }
      }
      setSelectedEssentials(sel);
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setLoadingEssentials(false);
    }
  }, []);

  useEffect(() => {
    void loadDebloat();
  }, [loadDebloat]);

  useEffect(() => {
    if (subTab === "winget" && !upgradesLoadedOnce) {
      void loadWinget();
    }
    if (subTab === "kit" && !essentialsLoadedOnce) {
      void loadEssentials();
    }
  }, [subTab, upgradesLoadedOnce, loadWinget, essentialsLoadedOnce, loadEssentials]);

  const { installedSafe, installedOptional, chosenIds } = useMemo(() => {
    const safe: DebloatScanState["safeItems"] = [];
    const opt: DebloatScanState["optionalItems"] = [];
    const chosen: string[] = [];
    if (scan) {
      for (const i of scan.safeItems) {
        if (i.installed) {
          safe.push(i);
          if (selectedIds[i.id] && !i.blockedReason) chosen.push(i.id);
        }
      }
      for (const i of scan.optionalItems) {
        if (i.installed) {
          opt.push(i);
          if (selectedIds[i.id] && !i.blockedReason) chosen.push(i.id);
        }
      }
    }
    return { installedSafe: safe, installedOptional: opt, chosenIds: chosen };
  }, [scan, selectedIds]);

  const handleRemoveSelected = async () => {
    if (chosenIds.length === 0 || removing) return;
    setRemoving(true);
    setFeedback(null);
    try {
      const res = await removeBloatPackages(chosenIds);
      setDebloatRes(res);
      await loadDebloat();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setRemoving(false);
    }
  };

  const handleToggleAntiReinstall = async () => {
    if (!scan || togglingPolicy) return;
    setTogglingPolicy(true);
    setFeedback(null);
    try {
      const msg = await setAntiReinstallPolicy(!scan.antiReinstallEnabled);
      setFeedback({ ok: true, msg });
      await loadDebloat();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setTogglingPolicy(false);
    }
  };

  const handleRunUpgrades = async (all: boolean) => {
    const ids = all
      ? upgrades.map((u) => u.id)
      : upgrades.filter((u) => selectedUpgrades[u.id]).map((u) => u.id);
    if (ids.length === 0 || upgrading) return;
    setUpgrading(true);
    setFeedback(null);
    try {
      const res = await runWingetUpgrade(ids);
      setUpgradeResult(res);
      await loadWinget();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setUpgrading(false);
    }
  };

  const handleInstallEssentials = async () => {
    const ids = essentials
      .filter((a) => !a.installed && selectedEssentials[a.wingetId])
      .map((a) => a.wingetId);
    if (ids.length === 0 || installingEssentials) return;
    setInstallingEssentials(true);
    setFeedback(null);
    setEssentialResult(null);
    try {
      const res = await installEssentialApps(ids);
      setEssentialResult(res);
      await loadEssentials();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setInstallingEssentials(false);
    }
  };

  return (
    <div className="space-y-6">
      {/* Subtabs */}
      <div className="flex flex-wrap items-center gap-2 border-b border-white/8 pb-3">
        {(
          [
            ["debloat", "Debloater Quirúrgico (Nivel 1 & 2)", PackageX],
            ["oem", `Detector OEM & Antivirus (${scan?.oemItems.length ?? 0})`, Cpu],
            ["winget", "Actualizador Silencioso (winget)", ArrowUpCircle],
            ["kit", "Kit PC Nueva (winget)", PackagePlus],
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

      {feedback && (
        <div
          className={`rounded-xl px-4 py-3 text-xs border flex items-center gap-2 ${
            feedback.ok
              ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-200"
              : "bg-rose-500/10 border-rose-500/30 text-rose-200"
          }`}
        >
          {feedback.ok ? (
            <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
          ) : (
            <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0" />
          )}
          <span>{feedback.msg}</span>
        </div>
      )}

      {debloatRes && (
        <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 text-xs text-emerald-200">
          <strong>{debloatRes.message}</strong>{" "}
          {debloatRes.removed.length > 0 && (
            <span>Guardado en Centro de Seguridad para reinstalar en 1 clic si lo necesitás.</span>
          )}
        </div>
      )}

      {/* SUBTAB 1: DEBLOATER */}
      {subTab === "debloat" && (
        <div className="space-y-5">
          {/* Red List Protection Strip */}
          <div className="rounded-2xl bg-white/[0.02] border border-emerald-500/25 p-4 space-y-2">
            <span className="text-xs font-bold text-emerald-300 flex items-center gap-1.5">
              <Shield className="w-4 h-4" />
              Lista Roja Intocable (Protegida por código — nunca se borran):
            </span>
            <div className="flex flex-wrap gap-1.5">
              {RED_LIST_BADGES.map((b) => (
                <span
                  key={b}
                  className="text-[11px] px-2.5 py-0.5 rounded-md bg-emerald-500/10 text-emerald-200 border border-emerald-500/20"
                >
                  {b}
                </span>
              ))}
            </div>
          </div>

          {/* Anti-Reinstall + Copilot Policy */}
          <div className="glass-panel rounded-2xl p-4 flex flex-wrap items-center justify-between gap-4">
            <div className="space-y-1 max-w-2xl">
              <span className="text-sm font-bold text-white">
                Evitar Reinstalación Silenciosa de Apps Promo + Política Copilot Off
              </span>
              <p className="text-xs text-zinc-400">
                Desactiva <code className="text-cyan-300">SilentInstalledAppsEnabled</code> para que Windows Update no vuelva a instalar TikTok/Clipchamp/stubs y apaga Copilot por política reversible.
              </p>
            </div>
            <button
              disabled={togglingPolicy || !scan}
              onClick={() => void handleToggleAntiReinstall()}
              className={`relative w-12 h-6 rounded-full transition-colors cursor-pointer shrink-0 flex items-center px-1 ${
                scan?.antiReinstallEnabled ? "bg-emerald-500" : "bg-zinc-700"
              }`}
            >
              <span
                className={`w-4 h-4 rounded-full bg-white shadow transition-transform ${
                  scan?.antiReinstallEnabled ? "translate-x-6" : "translate-x-0"
                }`}
              />
            </button>
          </div>

          {/* Tier 1 & Tier 2 Lists */}
          <div className="glass-panel rounded-2xl p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="text-base font-bold text-white">
                  Apps Detectadas en tu PC ({installedSafe.length} Bloat Seguro ·{" "}
                  {installedOptional.length} Opcionales)
                </h3>
                <p className="text-xs text-zinc-400 mt-0.5">
                  Lista blanca estricta sin comodines. Todo paquete con ID de Store queda respaldado en Centro de Seguridad.
                </p>
              </div>
              <button
                disabled={removing || chosenIds.length === 0}
                onClick={() => void handleRemoveSelected()}
                className="px-4 py-2.5 rounded-xl bg-rose-500 hover:bg-rose-400 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-2 cursor-pointer"
              >
                {removing ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : (
                  <PackageX className="w-4 h-4" />
                )}
                Desinstalar seleccionados ({chosenIds.length})
              </button>
            </div>

            {loading ? (
              <div className="py-10 flex items-center justify-center gap-2 text-xs text-zinc-400">
                <Loader2 className="w-4 h-4 animate-spin text-cyan-400" />
                Escaneando paquetes Appx instalados...
              </div>
            ) : installedSafe.length === 0 && installedOptional.length === 0 ? (
              <div className="rounded-xl border border-emerald-500/25 bg-emerald-500/10 p-6 text-center text-xs text-emerald-200 flex flex-col items-center gap-2">
                <PackageCheck className="w-6 h-6 text-emerald-400" />
                Tu Windows ya está libre del bloatware evaluado en Nivel 1 y Nivel 2.
              </div>
            ) : (
              <div className="space-y-4">
                {installedSafe.length > 0 && (
                  <div className="space-y-2">
                    <span className="text-xs font-semibold text-cyan-300 block">
                      Nivel 1 · Basura Segura (Pre-seleccionada)
                    </span>
                    {installedSafe.map((item) => (
                      <label
                        key={item.id}
                        className="rounded-xl bg-white/[0.02] border border-white/8 p-3.5 flex items-start gap-3 cursor-pointer"
                      >
                        <input
                          type="checkbox"
                          checked={!!selectedIds[item.id]}
                          onChange={(e) =>
                            setSelectedIds((prev) => ({
                              ...prev,
                              [item.id]: e.target.checked,
                            }))
                          }
                          className="mt-1 accent-cyan-400 w-4 h-4"
                        />
                        <div className="min-w-0">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-xs font-bold text-white">
                              {item.displayName}
                            </span>
                            <span className="text-[10px] font-mono text-zinc-500">
                              {item.packageName}
                            </span>
                          </div>
                          <p className="text-xs text-zinc-400 mt-0.5">{item.description}</p>
                        </div>
                      </label>
                    ))}
                  </div>
                )}

                {installedOptional.length > 0 && (
                  <div className="space-y-2">
                    <span className="text-xs font-semibold text-amber-300 block">
                      Nivel 2 · Apps Opcionales (Desmarcadas por defecto)
                    </span>
                    {installedOptional.map((item) => {
                      const blocked = !!item.blockedReason;
                      return (
                        <label
                          key={item.id}
                          className={`rounded-xl border p-3.5 flex items-start gap-3 ${
                            blocked
                              ? "bg-rose-950/20 border-rose-500/25 cursor-not-allowed"
                              : "bg-white/[0.02] border-white/8 cursor-pointer"
                          }`}
                        >
                          {blocked ? (
                            <Lock className="w-4 h-4 text-rose-400 mt-1 shrink-0" />
                          ) : (
                            <input
                              type="checkbox"
                              checked={!!selectedIds[item.id]}
                              onChange={(e) =>
                                setSelectedIds((prev) => ({
                                  ...prev,
                                  [item.id]: e.target.checked,
                                }))
                              }
                              className="mt-1 accent-cyan-400 w-4 h-4"
                            />
                          )}
                          <div className="min-w-0 space-y-1">
                            <span className="text-xs font-bold text-white block">
                              {item.displayName}
                            </span>
                            <p className="text-xs text-zinc-400">{item.description}</p>
                            {item.blockedReason ? (
                              <p className="text-[11px] text-rose-300 font-medium">
                                {item.blockedReason}
                              </p>
                            ) : (
                              <p className="text-[11px] text-emerald-300/90">
                                {item.safetyNote}
                              </p>
                            )}
                          </div>
                        </label>
                      );
                    })}
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      )}

      {/* SUBTAB 2: OEM & ANTIVIRUS DETECTOR */}
      {subTab === "oem" && (
        <div className="glass-panel rounded-2xl p-5 space-y-4">
          <div>
            <h3 className="text-base font-bold text-white">
              Detector de Bloatware OEM y Antivirus de Terceros
            </h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Recomendaciones adaptadas a tu hardware (Desktop vs Notebook). Nunca se desinstalan automáticamente para no afectar curvas de ventiladores o MUX Switch.
            </p>
          </div>

          {scan && scan.oemItems.length === 0 ? (
            <div className="rounded-xl border border-emerald-500/25 bg-emerald-500/10 p-6 text-center text-xs text-emerald-200 flex flex-col items-center gap-2">
              <ShieldCheck className="w-6 h-6 text-emerald-400" />
              No se detectaron suites OEM pesadas ni antivirus preinstalados (McAfee, Norton, Armoury Crate, MSI Center, etc.).
            </div>
          ) : (
            <div className="space-y-3">
              {scan?.oemItems.map((oem) => (
                <div
                  key={oem.id}
                  className="rounded-xl bg-amber-500/[0.06] border border-amber-500/25 p-4 space-y-1.5 text-xs"
                >
                  <div className="flex items-center justify-between">
                    <span className="font-bold text-white text-sm">{oem.displayName}</span>
                    <span className="text-[10px] px-2 py-0.5 rounded bg-amber-500/15 text-amber-300 border border-amber-500/25">
                      {oem.category}
                    </span>
                  </div>
                  <p className="text-zinc-300">{oem.oemGuidance}</p>
                  <p className="text-[11px] text-zinc-400">{oem.safetyNote}</p>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* SUBTAB 3: WINGET SILENT UPDATER */}
      {subTab === "winget" && (
        <div className="glass-panel rounded-2xl p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="text-base font-bold text-white">
                Actualizador Silencioso de Programas (`winget`)
              </h3>
              <p className="text-xs text-zinc-400 mt-0.5">
                Detecta programas desactualizados (Discord, navegadores, runtimes, utilidades) y los actualiza sin abrir instaladores.
              </p>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <button
                disabled={loadingUpgrades || upgrading}
                onClick={() => void loadWinget()}
                className="px-3 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
              >
                <RefreshCw className={`w-3.5 h-3.5 ${loadingUpgrades ? "animate-spin" : ""}`} />
                Buscar actualizaciones
              </button>
              <button
                disabled={upgrading || upgrades.length === 0}
                onClick={() => void handleRunUpgrades(false)}
                className="px-3.5 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-40 text-slate-950 text-xs font-bold flex items-center gap-1.5 cursor-pointer"
              >
                {upgrading ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <ArrowUpCircle className="w-3.5 h-3.5" />}
                Actualizar seleccionados
              </button>
            </div>
          </div>

          {upgradeResult && (
            <div className="rounded-xl border border-cyan-500/30 bg-cyan-500/10 px-4 py-3 text-xs text-cyan-100">
              {upgradeResult.outputSummary}
            </div>
          )}

          {loadingUpgrades ? (
            <div className="py-10 flex items-center justify-center gap-2 text-xs text-zinc-400">
              <Loader2 className="w-4 h-4 animate-spin text-cyan-400" />
              Consultando catálogo winget...
            </div>
          ) : upgrades.length === 0 ? (
            <div className="rounded-xl border border-emerald-500/25 bg-emerald-500/10 p-6 text-center text-xs text-emerald-200">
              ¡Todos tus programas gestionados por winget están al día!
            </div>
          ) : (
            <div className="space-y-2 max-h-[420px] overflow-y-auto pr-1">
              {upgrades.map((u) => (
                <label
                  key={u.id}
                  className="tp-list-item rounded-xl bg-white/[0.02] border border-white/8 p-3.5 flex items-center justify-between gap-3 text-xs cursor-pointer"
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <input
                      type="checkbox"
                      checked={!!selectedUpgrades[u.id]}
                      onChange={(e) =>
                        setSelectedUpgrades((prev) => ({
                          ...prev,
                          [u.id]: e.target.checked,
                        }))
                      }
                      className="accent-cyan-400 w-4 h-4"
                    />
                    <div className="min-w-0">
                      <span className="font-bold text-white block truncate">{u.name}</span>
                      <span className="text-[11px] font-mono text-zinc-500">{u.id}</span>
                    </div>
                  </div>
                  <div className="text-right shrink-0 font-mono">
                    <span className="text-zinc-400">{u.installedVersion}</span>
                    <span className="text-zinc-500 mx-1.5">→</span>
                    <span className="text-emerald-300 font-bold">{u.availableVersion}</span>
                  </div>
                </label>
              ))}
            </div>
          )}
        </div>
      )}

      {/* SUBTAB 4: KIT PC NUEVA (WINGET) */}
      {subTab === "kit" && (
        <div className="glass-panel rounded-2xl p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="text-base font-bold text-white flex items-center gap-2">
                <PackagePlus className="w-4 h-4 text-cyan-400" />
                Kit PC Recién Formateada (Instalación Limpia vía winget)
              </h3>
              <p className="text-xs text-zinc-400 mt-0.5">
                Instalá tus programas esenciales desde los repositorios oficiales de Microsoft winget sin bajar instaladores web llenos de barras o bloatware.
              </p>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <button
                disabled={loadingEssentials || installingEssentials}
                onClick={() => void loadEssentials()}
                className="px-3 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
              >
                <RefreshCw className={`w-3.5 h-3.5 ${loadingEssentials ? "animate-spin" : ""}`} />
                Re-verificar
              </button>
              <button
                disabled={loadingEssentials || installingEssentials}
                onClick={() => {
                  const sel: Record<string, boolean> = {};
                  for (const a of essentials) {
                    if (!a.installed) sel[a.wingetId] = true;
                  }
                  setSelectedEssentials(sel);
                }}
                className="px-3 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 cursor-pointer"
              >
                Seleccionar faltantes
              </button>
              <button
                disabled={
                  installingEssentials ||
                  essentials.filter((a) => !a.installed && selectedEssentials[a.wingetId]).length === 0
                }
                onClick={() => void handleInstallEssentials()}
                className="px-3.5 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-40 text-slate-950 text-xs font-bold flex items-center gap-1.5 cursor-pointer"
              >
                {installingEssentials ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                ) : (
                  <Download className="w-3.5 h-3.5" />
                )}
                {installingEssentials
                  ? "Instalando..."
                  : `Instalar seleccionados (${
                      essentials.filter((a) => !a.installed && selectedEssentials[a.wingetId]).length
                    })`}
              </button>
            </div>
          </div>

          {essentialResult && (
            <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 text-xs text-emerald-100">
              {essentialResult.summary}
            </div>
          )}

          {loadingEssentials ? (
            <div className="py-10 flex items-center justify-center gap-2 text-xs text-zinc-400">
              <Loader2 className="w-4 h-4 animate-spin text-cyan-400" />
              Detectando programas esenciales instalados...
            </div>
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {essentials.map((app) => (
                <label
                  key={app.wingetId}
                  className={`tp-list-item rounded-xl border p-3.5 flex items-start justify-between gap-3 text-xs transition-colors ${
                    app.installed
                      ? "bg-emerald-500/[0.04] border-emerald-500/20 cursor-default"
                      : "bg-white/[0.02] border-white/8 hover:border-cyan-500/30 cursor-pointer"
                  }`}
                >
                  <div className="flex items-start gap-3 min-w-0">
                    {app.installed ? (
                      <CheckCircle2 className="w-4 h-4 text-emerald-400 mt-0.5 shrink-0" />
                    ) : (
                      <input
                        type="checkbox"
                        checked={!!selectedEssentials[app.wingetId]}
                        onChange={(e) =>
                          setSelectedEssentials((prev) => ({
                            ...prev,
                            [app.wingetId]: e.target.checked,
                          }))
                        }
                        className="mt-0.5 accent-cyan-400 w-4 h-4 shrink-0"
                      />
                    )}
                    <div className="min-w-0 space-y-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="font-bold text-white">{app.name}</span>
                        <span className="text-[10px] px-2 py-0.5 rounded bg-white/5 text-zinc-300 border border-white/10">
                          {app.category}
                        </span>
                      </div>
                      <p className="text-zinc-400">{app.description}</p>
                      <span className="text-[10px] font-mono text-zinc-500 block">
                        {app.wingetId}
                      </span>
                    </div>
                  </div>
                  {app.installed && (
                    <span className="text-[10px] px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 border border-emerald-500/25 font-semibold shrink-0">
                      Ya instalada
                    </span>
                  )}
                </label>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

import {
  useCallback,
  useDeferredValue,
  useEffect,
  useMemo,
  useState,
} from "react";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  Bot,
  CheckCircle2,
  Gamepad2,
  Loader2,
  Plus,
  Power,
  RefreshCw,
  Search,
  Shield,
  ShieldAlert,
  Volume2,
  X,
  Zap,
} from "lucide-react";
import {
  activateGamingBoost,
  deactivateGamingBoost,
  getAppSettings,
  getGamingState,
  listStartupItems,
  restartAudioServices,
  saveAppSettings,
  toggleStartupItem,
} from "../lib/tauri";
import type { AppSettings, GamingBoostState, StartupItem } from "../types/system";

const PROTECTED_WHITELIST_BADGES = [
  "Discord",
  "OBS Studio",
  "Logitech G HUB / Razer / iCUE",
  "Vanguard / EAC / BattlEye",
  "WebView2 & Windows Core",
];

interface GamingViewProps {
  isAdmin?: boolean;
  onAfterChange?: () => void;
}

export function GamingView({ isAdmin = false, onAfterChange }: GamingViewProps) {
  const [boost, setBoost] = useState<GamingBoostState | null>(null);
  const [selectedExes, setSelectedExes] = useState<Record<string, boolean>>({});
  const [pauseWsearch, setPauseWsearch] = useState(true);
  const [relaunchApps, setRelaunchApps] = useState(false);
  const [boostBusy, setBoostBusy] = useState(false);

  const [appSettings, setAppSettings] = useState<AppSettings | null>(null);
  const [newGameExe, setNewGameExe] = useState("");
  const [audioBusy, setAudioBusy] = useState(false);
  const [actionNotice, setActionNotice] = useState<{ ok: boolean; msg: string } | null>(null);

  const [startup, setStartup] = useState<StartupItem[]>([]);
  const [startupLoading, setStartupLoading] = useState(true);
  const [searchQuery, setSearchQuery] = useState("");
  const [togglingId, setTogglingId] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    setStartupLoading(true);
    try {
      const [gState, sItems, cfg] = await Promise.all([
        getGamingState(),
        listStartupItems(),
        getAppSettings().catch(() => null),
      ]);
      setBoost(gState);
      setStartup(sItems);
      if (cfg) setAppSettings(cfg);
      const defaults: Record<string, boolean> = {};
      for (const c of gState.runningCandidates) {
        defaults[c.exeName] = c.category !== "Navegador";
      }
      setSelectedExes(defaults);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setStartupLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  useEffect(() => {
    const unlistenPromise = listen<GamingBoostState>("gaming-state-changed", (event) => {
      setBoost(event.payload);
    });
    return () => {
      void unlistenPromise.then((u) => u());
    };
  }, []);

  const updateSettingsPatch = (patch: Partial<AppSettings>) => {
    setAppSettings((prev) => {
      if (!prev) return prev;
      const next = { ...prev, ...patch };
      void saveAppSettings(next).catch((err) => setErrorMsg(String(err)));
      return next;
    });
  };

  const handleAddWatchedGame = () => {
    let exe = newGameExe.trim();
    if (!exe) return;
    if (!exe.toLowerCase().endsWith(".exe")) exe = `${exe}.exe`;
    const exeLower = exe.toLowerCase();
    setAppSettings((prev) => {
      if (!prev) return prev;
      if (prev.autoGamingExes.some((x) => x.toLowerCase() === exeLower)) {
        return prev;
      }
      const next = { ...prev, autoGamingExes: [...prev.autoGamingExes, exe] };
      void saveAppSettings(next).catch((err) => setErrorMsg(String(err)));
      return next;
    });
    setNewGameExe("");
  };

  const handleRemoveWatchedGame = (exe: string) => {
    setAppSettings((prev) => {
      if (!prev) return prev;
      const next = {
        ...prev,
        autoGamingExes: prev.autoGamingExes.filter((x) => x !== exe),
      };
      void saveAppSettings(next).catch((err) => setErrorMsg(String(err)));
      return next;
    });
  };

  const handleAudioQuickFix = async () => {
    if (audioBusy) return;
    setAudioBusy(true);
    setActionNotice(null);
    setErrorMsg(null);
    try {
      const msg = await restartAudioServices();
      setActionNotice({ ok: true, msg });
    } catch (err) {
      setActionNotice({ ok: false, msg: String(err) });
    } finally {
      setAudioBusy(false);
    }
  };

  const handleActivateBoost = async () => {
    if (!boost || boostBusy) return;
    setBoostBusy(true);
    setErrorMsg(null);
    try {
      const exes = boost.runningCandidates
        .filter((c) => selectedExes[c.exeName])
        .map((c) => c.exeName);
      const updated = await activateGamingBoost(exes, pauseWsearch);
      setBoost(updated);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBoostBusy(false);
    }
  };

  const handleDeactivateBoost = async () => {
    if (boostBusy) return;
    setBoostBusy(true);
    setErrorMsg(null);
    try {
      const updated = await deactivateGamingBoost(relaunchApps);
      setBoost(updated);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBoostBusy(false);
    }
  };

  const handleToggleStartup = async (item: StartupItem) => {
    setTogglingId(item.id);
    setErrorMsg(null);
    try {
      await toggleStartupItem(item.scope, item.name, !item.enabled);
      setStartup((prev) =>
        prev.map((s) => (s.id === item.id ? { ...s, enabled: !s.enabled } : s))
      );
      onAfterChange?.();
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setTogglingId(null);
    }
  };

  const deferredQuery = useDeferredValue(searchQuery);

  const filteredStartup = useMemo(() => {
    const q = deferredQuery.trim().toLowerCase();
    if (!q) return startup;
    return startup.filter(
      (s) =>
        s.name.toLowerCase().includes(q) || s.command.toLowerCase().includes(q)
    );
  }, [startup, deferredQuery]);

  const selectedRamMb = useMemo(() => {
    if (!boost) return 0;
    let sum = 0;
    for (const c of boost.runningCandidates) {
      if (selectedExes[c.exeName]) sum += c.ramMb;
    }
    return sum;
  }, [boost, selectedExes]);

  return (
    <div className="space-y-6">
      {boost?.recoveredBoostNotice && (
        <div className="rounded-2xl border border-amber-500/35 bg-amber-500/10 p-4 flex items-start gap-3 text-xs text-amber-100">
          <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
          <span>{boost.recoveredBoostNotice}</span>
        </div>
      )}

      {errorMsg && (
        <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 px-4 py-3 text-xs text-rose-200">
          {errorMsg}
        </div>
      )}

      {/* PRE-GAME BOOST PANEL */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="flex items-start gap-3">
            <div className="p-2.5 rounded-xl bg-emerald-500/15 border border-emerald-500/25">
              <Gamepad2 className="w-5 h-5 text-emerald-400" />
            </div>
            <div>
              <h3 className="text-base font-bold text-white">
                Pre-Game Boost Temporal (con Watchdog Anti-Corte)
              </h3>
              <p className="text-xs text-zinc-400 mt-0.5">
                Cierra launchers/updaters secundarios elegidos y pausa temporalmente el indexador de búsqueda. RAM disponible actual:{" "}
                <strong className="text-cyan-300">
                  {boost ? `${boost.availableRamGb.toFixed(1)} GB` : "..."}
                </strong>
              </p>
            </div>
          </div>

          <button
            onClick={() => void loadAll()}
            className="px-3 py-1.5 rounded-xl bg-white/5 hover:bg-white/10 text-xs text-zinc-300 border border-white/10 flex items-center gap-1.5 cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            Actualizar procesos
          </button>
        </div>

        {/* Protected Whitelist Strip */}
        <div className="rounded-xl bg-white/[0.02] border border-white/8 p-3 flex flex-wrap items-center gap-2 text-[11px]">
          <span className="text-emerald-300 font-semibold flex items-center gap-1 mr-1">
            <Shield className="w-3.5 h-3.5" />
            Lista Blanca Intocable:
          </span>
          {PROTECTED_WHITELIST_BADGES.map((b) => (
            <span
              key={b}
              className="px-2 py-0.5 rounded-md bg-emerald-500/10 text-emerald-200 border border-emerald-500/20"
            >
              {b}
            </span>
          ))}
        </div>

        {boost?.isActive && boost.activeSession ? (
          <div className="rounded-2xl border border-emerald-500/35 bg-emerald-500/10 p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <span className="text-xs font-bold uppercase tracking-wider text-emerald-300 flex items-center gap-1.5">
                  <CheckCircle2 className="w-4 h-4" />
                  Modo Juego Activo desde {boost.activeSession.startedAt}
                  {boost.activeSession.autoTriggeredBy && (
                    <span className="px-2 py-0.5 rounded bg-cyan-500/20 text-cyan-200 border border-cyan-500/30 text-[10px]">
                      Auto · {boost.activeSession.autoTriggeredBy}
                    </span>
                  )}
                </span>
                <p className="text-xs text-zinc-200 mt-1">
                  Apps cerradas: {boost.activeSession.closedApps.length} (~
                  {boost.activeSession.estimatedFreedMb.toFixed(0)} MB liberados) ·
                  Windows Search:{" "}
                  {boost.activeSession.pausedWsearch ? "Pausado" : "Sin cambios"}
                </p>
              </div>

              <div className="flex flex-wrap items-center gap-3">
                <label className="text-xs text-zinc-200 flex items-center gap-1.5 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={relaunchApps}
                    onChange={(e) => setRelaunchApps(e.target.checked)}
                    className="accent-cyan-400"
                  />
                  Reabrir apps cerradas
                </label>
                <button
                  disabled={boostBusy}
                  onClick={() => void handleDeactivateBoost()}
                  className="px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
                >
                  {boostBusy ? (
                    <Loader2 className="w-4 h-4 animate-spin" />
                  ) : (
                    <Power className="w-4 h-4" />
                  )}
                  Salir de Modo Juego y Restaurar
                </button>
              </div>
            </div>
          </div>
        ) : (
          <div className="space-y-3">
            {boost && boost.runningCandidates.length > 0 ? (
              <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
                {boost.runningCandidates.map((cand) => {
                  const checked = !!selectedExes[cand.exeName];
                  return (
                    <label
                      key={cand.exeName}
                      className={`rounded-xl p-3 border flex items-center justify-between gap-3 cursor-pointer transition-colors ${
                        checked
                          ? "bg-cyan-500/[0.07] border-cyan-500/30"
                          : "bg-white/[0.02] border-white/8"
                      }`}
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <input
                          type="checkbox"
                          checked={checked}
                          onChange={(e) =>
                            setSelectedExes((prev) => ({
                              ...prev,
                              [cand.exeName]: e.target.checked,
                            }))
                          }
                          className="accent-cyan-400 w-4 h-4"
                        />
                        <div className="min-w-0">
                          <span className="text-xs font-semibold text-white block truncate">
                            {cand.displayName}
                          </span>
                          <span className="text-[11px] text-zinc-400">
                            {cand.category} · {cand.processCount} proceso(s)
                          </span>
                        </div>
                      </div>
                      <span className="text-xs font-mono text-cyan-300 shrink-0">
                        {cand.ramMb.toFixed(0)} MB
                      </span>
                    </label>
                  );
                })}
              </div>
            ) : (
              <div className="rounded-xl border border-dashed border-white/10 p-4 text-xs text-zinc-400 text-center">
                No hay launchers secundarios ni updaters pesados corriendo en este momento.
              </div>
            )}

            <div className="flex flex-wrap items-center justify-between gap-3 pt-2">
              <label className="text-xs text-zinc-300 flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={pauseWsearch}
                  onChange={(e) => setPauseWsearch(e.target.checked)}
                  className="accent-cyan-400 w-4 h-4"
                />
                Pausar temporalmente Windows Search Indexer (`WSearch`) durante la partida
              </label>

              <button
                disabled={boostBusy}
                onClick={() => void handleActivateBoost()}
                className="px-5 py-2.5 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-50 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
              >
                {boostBusy ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : (
                  <Zap className="w-4 h-4" />
                )}
                Activar Modo Juego
                {selectedRamMb > 0 ? ` (libera ~${selectedRamMb.toFixed(0)} MB)` : ""}
              </button>
            </div>
          </div>
        )}
      </section>

      {/* AUTO-GAMING + AUDIO QUICK-FIX */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <section className="glass-panel rounded-2xl p-5 space-y-3.5">
          <div className="flex items-start justify-between gap-3">
            <div className="flex items-start gap-2.5">
              <div className="p-2 rounded-xl bg-cyan-500/15 border border-cyan-500/25">
                <Bot className="w-4 h-4 text-cyan-400" />
              </div>
              <div>
                <h3 className="text-sm font-bold text-white">
                  Auto-Modo Juego (Vigilancia en 2° Plano)
                </h3>
                <p className="text-[11px] text-zinc-400 mt-0.5">
                  Activa el Modo Juego automáticamente cuando abrís un juego de tu lista y lo restaura al cerrarlo.
                </p>
              </div>
            </div>
            {appSettings && (
              <button
                onClick={() =>
                  updateSettingsPatch({ autoGamingEnabled: !appSettings.autoGamingEnabled })
                }
                className={`relative w-11 h-6 rounded-full transition-colors cursor-pointer shrink-0 flex items-center px-1 ${
                  appSettings.autoGamingEnabled ? "bg-emerald-500" : "bg-zinc-700"
                }`}
              >
                <span
                  className={`w-4 h-4 rounded-full bg-white shadow transition-transform ${
                    appSettings.autoGamingEnabled ? "translate-x-5" : "translate-x-0"
                  }`}
                />
              </button>
            )}
          </div>

          {appSettings && (
            <>
              <label className="text-xs text-zinc-300 flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={appSettings.autoGamingPauseWsearch}
                  onChange={(e) =>
                    updateSettingsPatch({ autoGamingPauseWsearch: e.target.checked })
                  }
                  className="accent-cyan-400"
                />
                Pausar también `WSearch` automáticamente al detectar un juego
              </label>

              <div className="flex gap-2">
                <input
                  type="text"
                  value={newGameExe}
                  onChange={(e) => setNewGameExe(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") handleAddWatchedGame();
                  }}
                  placeholder="Agregar .exe (ej: warzone.exe)"
                  className="flex-1 px-3 py-1.5 rounded-xl bg-[#090c12] border border-white/10 text-xs text-white focus:outline-none focus:border-cyan-500/50"
                />
                <button
                  onClick={handleAddWatchedGame}
                  className="px-3 py-1.5 rounded-xl bg-cyan-500/15 hover:bg-cyan-500/25 text-cyan-200 border border-cyan-500/30 text-xs font-semibold flex items-center gap-1 cursor-pointer"
                >
                  <Plus className="w-3.5 h-3.5" />
                  Sumar
                </button>
              </div>

              <div className="flex flex-wrap gap-1.5 max-h-28 overflow-y-auto pt-1">
                {appSettings.autoGamingExes.map((exe) => (
                  <span
                    key={exe}
                    className="inline-flex items-center gap-1 px-2 py-0.5 rounded-lg bg-white/[0.04] border border-white/10 text-[11px] font-mono text-zinc-200"
                  >
                    {exe}
                    <button
                      onClick={() => handleRemoveWatchedGame(exe)}
                      className="text-zinc-500 hover:text-rose-400 cursor-pointer"
                    >
                      <X className="w-3 h-3" />
                    </button>
                  </span>
                ))}
              </div>
            </>
          )}
        </section>

        <section className="glass-panel rounded-2xl p-5 flex flex-col justify-between gap-4">
          <div className="space-y-2">
            <div className="flex items-start gap-2.5">
              <div className="p-2 rounded-xl bg-violet-500/15 border border-violet-500/25">
                <Volume2 className="w-4 h-4 text-violet-400" />
              </div>
              <div>
                <h3 className="text-sm font-bold text-white">Audio Quick-Fix</h3>
                <p className="text-[11px] text-zinc-400 mt-0.5">
                  ¿Se te congeló el audio, crackea el sonido en Discord o no te toma los auriculares USB? Reinicia `Audiosrv` y `AudioEndpointBuilder` en 1 clic sin reiniciar la PC.
                </p>
              </div>
            </div>

            {actionNotice && (
              <div
                className={`rounded-xl px-3 py-2 text-xs border ${
                  actionNotice.ok
                    ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-200"
                    : "bg-rose-500/10 border-rose-500/30 text-rose-200"
                }`}
              >
                {actionNotice.msg}
              </div>
            )}
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-white/8">
            <span className="text-[11px] text-zinc-400">
              {isAdmin
                ? "Permisos de Administrador activos"
                : "Requiere ejecutar TunigPulse como Administrador"}
            </span>
            <button
              disabled={!isAdmin || audioBusy}
              onClick={() => void handleAudioQuickFix()}
              className="px-4 py-2 rounded-xl bg-violet-500/20 hover:bg-violet-500/30 disabled:opacity-40 text-violet-100 border border-violet-500/35 text-xs font-bold flex items-center gap-2 cursor-pointer"
            >
              {audioBusy ? (
                <Loader2 className="w-4 h-4 animate-spin" />
              ) : (
                <Volume2 className="w-4 h-4 text-violet-300" />
              )}
              Reiniciar Servicios de Audio
            </button>
          </div>
        </section>
      </div>

      {/* STARTUP APPS MANAGER */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-base font-bold text-white">
              Gestor de Programas al Inicio ({startup.filter((s) => s.enabled).length} activos /{" "}
              {startup.length} total)
            </h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Sincronizado con el Administrador de Tareas de Windows (`StartupApproved`): desactiva sin borrar el registro original.
            </p>
          </div>

          <div className="relative min-w-[220px]">
            <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Filtrar apps de inicio..."
              className="w-full pl-8 pr-3 py-1.5 rounded-xl bg-[#090c12] border border-white/10 text-xs text-white focus:outline-none focus:border-cyan-500/50"
            />
          </div>
        </div>

        {startupLoading ? (
          <div className="py-8 flex items-center justify-center gap-2 text-xs text-zinc-400">
            <Loader2 className="w-4 h-4 animate-spin text-cyan-400" />
            Leyendo claves Run y Carpeta Inicio...
          </div>
        ) : (
          <div className="space-y-2 max-h-[420px] overflow-y-auto pr-1">
            {filteredStartup.map((item) => {
              const busy = togglingId === item.id;
              return (
                <div
                  key={item.id}
                  className="tp-list-item rounded-xl bg-white/[0.02] border border-white/8 p-3.5 flex items-center justify-between gap-4"
                >
                  <div className="min-w-0 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-xs font-bold text-white">{item.name}</span>
                      <span className="text-[10px] px-2 py-0.5 rounded bg-white/5 text-zinc-400 border border-white/10">
                        {item.scopeLabel}
                      </span>
                      {item.isProtected && (
                        <span className="text-[10px] px-2 py-0.5 rounded bg-amber-500/15 text-amber-300 border border-amber-500/25 flex items-center gap-1">
                          <ShieldAlert className="w-3 h-3" />
                          Sistema / Anti-Cheat
                        </span>
                      )}
                    </div>
                    <p className="text-[11px] text-zinc-500 font-mono truncate">
                      {item.command}
                    </p>
                    {item.protectionNote && (
                      <p className="text-[11px] text-amber-300/90">
                        {item.protectionNote}
                      </p>
                    )}
                  </div>

                  <button
                    disabled={busy}
                    onClick={() => void handleToggleStartup(item)}
                    className={`relative w-11 h-6 rounded-full transition-colors cursor-pointer shrink-0 flex items-center px-1 ${
                      item.enabled ? "bg-emerald-500" : "bg-zinc-700"
                    }`}
                  >
                    {busy ? (
                      <Loader2 className="w-3.5 h-3.5 animate-spin text-white mx-auto" />
                    ) : (
                      <span
                        className={`w-4 h-4 rounded-full bg-white shadow transition-transform ${
                          item.enabled ? "translate-x-5" : "translate-x-0"
                        }`}
                      />
                    )}
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
}

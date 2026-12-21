import {
  startTransition,
  Suspense,
  useCallback,
  useEffect,
  useState,
} from "react";
import { listen } from "@tauri-apps/api/event";
import {
  ArrowRight,
  CircuitBoard,
  FileText,
  Loader2,
  Minimize2,
  RefreshCw,
  Share2,
  ShieldAlert,
  TrendingUp,
} from "lucide-react";
import { AuditSection } from "./components/AuditSection";
import { DashboardLiveSection } from "./components/DashboardLiveSection";
import { Sidebar } from "./components/Sidebar";
import {
  LazyBenchmarkView,
  LazyCleanerView,
  LazyDebloatView,
  LazyDiscordCardModal,
  LazyGamingView,
  LazyHardwareProView,
  LazyMaintenanceView,
  LazyNetworkView,
  LazyProLabView,
  LazySecurityView,
  LazySupportReportModal,
  LazyThermalsView,
  LazyTweaksView,
  LazyUpdateModal,
  preloadModal,
} from "./lib/lazyViews";
import {
  checkAppUpdate,
  fetchSystemAudit,
  hideToTray,
  relaunchAsAdmin,
} from "./lib/tauri";
import { applySkinToDocument, getInitialSkin, type SkinId } from "./lib/skins";
import type {
  AppUpdateInfo,
  NavTabId,
  SystemAuditResponse,
} from "./types/system";

const TAB_LOADING_FALLBACK = (
  <div className="glass-panel rounded-2xl p-8 flex items-center gap-3 text-xs text-zinc-400">
    <span className="inline-flex animate-spin">
      <Loader2 className="w-4 h-4 text-cyan-400" />
    </span>
    Cargando módulo...
  </div>
);

const MODAL_LOADING_FALLBACK = (
  <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
    <div className="glass-panel rounded-2xl px-6 py-4 flex items-center gap-2.5 text-xs text-zinc-300">
      <span className="inline-flex animate-spin">
        <Loader2 className="w-4 h-4 text-cyan-400" />
      </span>
      Abriendo ventana...
    </div>
  </div>
);

const TAB_TITLES: Record<NavTabId, string> = {
  dashboard: "Diagnóstico y Salud del Sistema",
  hardware: "Mi Hardware (Especificaciones Pro)",
  prolab: "Laboratorio Pro, Auditoría Forense & BIOS",
  thermals: "Temperaturas & Alertas en Vivo",
  benchmark: "Benchmark de Hardware (CPU, GPU DX12, RAM & SSD)",
  cleaner: "Limpieza Segura & Radar de Espacio",
  tweaks: "Optimización Inteligente (Hardware-Aware)",
  gaming: "Modo Juego & Programas de Inicio",
  network: "Red, Latencia & Ping Doctor",
  debloat: "Debloater Quirúrgico & Kit PC Nueva",
  maintenance: "Doctor de Crashes, Drivers & Reparación",
  security: "Centro de Seguridad & Rollback",
};

export function App() {
  const [activeTab, setActiveTab] = useState<NavTabId>("dashboard");
  const [audit, setAudit] = useState<SystemAuditResponse | null>(null);
  const [loadingAudit, setLoadingAudit] = useState<boolean>(true);
  const [refreshing, setRefreshing] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  const [showDiscordCard, setShowDiscordCard] = useState(false);
  const [showSupportModal, setShowSupportModal] = useState(false);
  const [showUpdateModal, setShowUpdateModal] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<AppUpdateInfo | null>(null);
  const [skinId, setSkinId] = useState<SkinId>(() => getInitialSkin());

  const handleSelectTab = useCallback((tab: NavTabId) => {
    startTransition(() => {
      setActiveTab(tab);
    });
  }, []);

  const handleOpenUpdates = useCallback(() => setShowUpdateModal(true), []);
  const handleCloseUpdates = useCallback(() => setShowUpdateModal(false), []);
  const handleOpenDiscord = useCallback(() => setShowDiscordCard(true), []);
  const handleCloseDiscord = useCallback(() => setShowDiscordCard(false), []);
  const handleOpenSupport = useCallback(() => setShowSupportModal(true), []);
  const handleCloseSupport = useCallback(() => setShowSupportModal(false), []);
  const handleGotoHardware = useCallback(() => {
    startTransition(() => {
      setActiveTab("hardware");
    });
  }, []);

  useEffect(() => {
    applySkinToDocument(skinId);
  }, [skinId]);

  useEffect(() => {
    let mounted = true;
    checkAppUpdate()
      .then((res) => {
        if (mounted) setUpdateInfo(res);
      })
      .catch(() => {
        // Silent background check: ignore offline or rate-limit errors
      });
    return () => {
      mounted = false;
    };
  }, []);

  const loadAudit = useCallback(async (forceRefresh = false) => {
    try {
      if (forceRefresh) setRefreshing(true);
      else setLoadingAudit(true);
      setError(null);
      const data = await fetchSystemAudit(forceRefresh);
      setAudit(data);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoadingAudit(false);
      setRefreshing(false);
    }
  }, []);

  const handleAuditChanged = useCallback(() => {
    void loadAudit(true);
  }, [loadAudit]);

  const handleRefreshAudit = useCallback(() => {
    void loadAudit(true);
  }, [loadAudit]);

  useEffect(() => {
    void loadAudit(false);
  }, [loadAudit]);

  useEffect(() => {
    const unlistenPromise = listen<NavTabId>("navigate-tab", (event) => {
      startTransition(() => {
        setActiveTab(event.payload);
      });
    });
    return () => {
      void unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

  const chassisLabel = audit
    ? audit.profile.os.chassis === "laptop"
      ? "Notebook"
      : audit.profile.os.chassis === "desktop"
      ? "Desktop"
      : "PC"
    : "Detectando...";

  const currentCFree =
    audit?.profile.disks.find((d) =>
      d.mountPoints.some((m) => m.toUpperCase().startsWith("C:"))
    )?.freeGb ?? 0;

  const scoreDelta =
    audit?.baseline ? audit.healthScore - audit.baseline.initialHealthScore : 0;
  const diskDelta =
    audit?.baseline
      ? Number((currentCFree - audit.baseline.initialCFreeGb).toFixed(1))
      : 0;
  const startupDelta =
    audit?.baseline
      ? audit.baseline.initialStartupCount -
        audit.profile.powerAndGaming.startupAppCount
      : 0;
  const hasImprovement = scoreDelta > 0 || diskDelta >= 0.3 || startupDelta > 0;

  return (
    <div className="h-screen overflow-hidden flex tp-app-bg bg-tech-grid text-zinc-100">
      <Sidebar
        activeTab={activeTab}
        onSelectTab={handleSelectTab}
        healthScore={audit?.healthScore ?? null}
        chassisLabel={chassisLabel}
        isAdmin={audit?.isAdmin ?? null}
        skinId={skinId}
        onChangeSkin={setSkinId}
        onOpenUpdates={handleOpenUpdates}
        availableUpdateVersion={
          updateInfo?.updateAvailable ? updateInfo.latestVersion : null
        }
      />

      <main className="flex-1 min-w-0 h-screen overflow-y-auto p-6 lg:p-8 space-y-6">
        {audit && !audit.isAdmin && (
          <div className="rounded-2xl border border-amber-500/35 bg-amber-500/10 px-4 py-3 flex flex-wrap items-center justify-between gap-3 text-xs">
            <div className="flex items-center gap-2.5 text-amber-100">
              <ShieldAlert className="w-4 h-4 text-amber-400 shrink-0" />
              <span>
                Ejecutando en modo estándar: algunas funciones (DNS, Hibernación, DISM/SFC, Puntos de Restauración) requieren permisos de Administrador.
              </span>
            </div>
            <button
              onClick={() => void relaunchAsAdmin()}
              className="px-3.5 py-1.5 rounded-xl bg-amber-500 hover:bg-amber-400 text-slate-950 font-bold cursor-pointer shrink-0"
            >
              Reiniciar como Administrador
            </button>
          </div>
        )}

        <header className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h2 className="text-xl font-bold text-white tracking-tight">
              {TAB_TITLES[activeTab]}
            </h2>
            <p className="text-xs text-zinc-400 mt-0.5">
              {audit
                ? `${audit.profile.os.osVersion} · Último escaneo: ${audit.profile.scannedAt}`
                : "Analizando hardware y configuración de Windows..."}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              onClick={() => void hideToTray()}
              title="Ocultar a la bandeja de Windows"
              className="px-3 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-300 text-xs font-medium border border-white/10 flex items-center gap-1.5 transition-colors cursor-pointer"
            >
              <Minimize2 className="w-3.5 h-3.5" />
              A Bandeja
            </button>
            <button
              disabled={!audit}
              onClick={handleOpenSupport}
              onMouseEnter={() => preloadModal("support")}
              onFocus={() => preloadModal("support")}
              className="px-3.5 py-2 rounded-xl bg-white/5 hover:bg-white/10 disabled:opacity-40 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-2 transition-colors cursor-pointer"
            >
              <FileText className="w-4 h-4 text-emerald-400" />
              Diagnóstico Discord
            </button>
            <button
              disabled={!audit}
              onClick={handleOpenDiscord}
              onMouseEnter={() => preloadModal("discord")}
              onFocus={() => preloadModal("discord")}
              className="px-3.5 py-2 rounded-xl bg-cyan-500/15 hover:bg-cyan-500/25 disabled:opacity-40 text-cyan-200 text-xs font-semibold border border-cyan-500/30 flex items-center gap-2 transition-colors cursor-pointer"
            >
              <Share2 className="w-4 h-4 text-cyan-400" />
              Spec Card PNG
            </button>
            <button
              disabled={refreshing || loadingAudit}
              onClick={handleRefreshAudit}
              className="px-3.5 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-50 text-slate-950 text-xs font-bold flex items-center gap-2 transition-colors cursor-pointer"
            >
              <span className={refreshing ? "inline-flex animate-spin" : "inline-flex"}>
                <RefreshCw className="w-4 h-4" />
              </span>
              Re-escanear
            </button>
          </div>
        </header>

        {activeTab === "dashboard" ? (
          <>
            <DashboardLiveSection profile={audit?.profile ?? null} />

            {audit?.baseline && hasImprovement ? (
              <div className="rounded-2xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 flex flex-wrap items-center justify-between gap-3 text-xs text-emerald-100">
                <div className="flex items-center gap-2">
                  <TrendingUp className="w-4 h-4 text-emerald-400 shrink-0" />
                  <span>
                    <strong>Progreso desde tu línea base ({audit.baseline.capturedAt}):</strong>
                    {scoreDelta > 0 ? ` +${scoreDelta} pts de salud` : ""}
                    {diskDelta >= 0.3 ? ` · +${diskDelta} GB recuperados en C:` : ""}
                    {startupDelta > 0 ? ` · ${startupDelta} apps menos al inicio` : ""}
                  </span>
                </div>
              </div>
            ) : null}

            {error ? (
              <div className="rounded-2xl border border-rose-500/30 bg-rose-500/10 p-4 text-sm text-rose-200">
                Error al escanear el sistema: {error}
              </div>
            ) : null}

            {loadingAudit && !audit ? (
              <div className="space-y-4">
                <div className="glass-panel rounded-2xl p-6 animate-pulse space-y-3">
                  <div className="h-4 w-64 bg-white/10 rounded" />
                  <div className="h-16 bg-white/5 rounded-xl" />
                  <div className="h-16 bg-white/5 rounded-xl" />
                </div>
              </div>
            ) : audit ? (
              <>
                <AuditSection
                  findings={audit.findings}
                  healthScore={audit.healthScore}
                  onNavigateTab={handleSelectTab}
                />

                <div className="glass-panel rounded-2xl p-4 flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-3 text-xs">
                    <div className="p-2 rounded-xl bg-cyan-500/15 border border-cyan-500/25">
                      <CircuitBoard className="w-4 h-4 text-cyan-400" />
                    </div>
                    <div>
                      <strong className="text-white block">
                        ¿Querés ver Motherboard, BIOS, Slots de RAM, Caché L2/L3 y SMART completo?
                      </strong>
                      <span className="text-zinc-400">
                        Movimos el detalle técnico completo a la pestaña dedicada Mi Hardware.
                      </span>
                    </div>
                  </div>
                  <button
                    onClick={handleGotoHardware}
                    className="px-3.5 py-2 rounded-xl bg-cyan-500/15 hover:bg-cyan-500/25 text-cyan-200 text-xs font-semibold border border-cyan-500/30 flex items-center gap-1.5 cursor-pointer"
                  >
                    Ir a Mi Hardware
                    <ArrowRight className="w-3.5 h-3.5" />
                  </button>
                </div>
              </>
            ) : null}
          </>
        ) : (
          <Suspense fallback={TAB_LOADING_FALLBACK}>
            {activeTab === "hardware" ? (
              <LazyHardwareProView
                profile={audit?.profile ?? null}
                isAdmin={audit?.isAdmin ?? false}
              />
            ) : activeTab === "prolab" ? (
              <LazyProLabView
                profile={audit?.profile ?? null}
                isAdmin={audit?.isAdmin ?? false}
                onAfterChange={handleAuditChanged}
                onNavigateTab={handleSelectTab}
              />
            ) : activeTab === "thermals" ? (
              <LazyThermalsView />
            ) : activeTab === "benchmark" ? (
              <LazyBenchmarkView />
            ) : activeTab === "cleaner" ? (
              <LazyCleanerView
                isAdmin={audit?.isAdmin ?? false}
                onAfterCleanup={handleAuditChanged}
              />
            ) : activeTab === "tweaks" ? (
              <LazyTweaksView
                profile={audit?.profile ?? null}
                onAfterChange={handleAuditChanged}
              />
            ) : activeTab === "gaming" ? (
              <LazyGamingView
                isAdmin={audit?.isAdmin ?? false}
                onAfterChange={handleAuditChanged}
              />
            ) : activeTab === "network" ? (
              <LazyNetworkView
                chassis={audit?.profile.os.chassis ?? "unknown"}
                isAdmin={audit?.isAdmin ?? false}
              />
            ) : activeTab === "debloat" ? (
              <LazyDebloatView />
            ) : activeTab === "maintenance" ? (
              <LazyMaintenanceView isAdmin={audit?.isAdmin ?? false} />
            ) : activeTab === "security" ? (
              <LazySecurityView
                isAdmin={audit?.isAdmin ?? false}
                onAfterRevert={handleAuditChanged}
              />
            ) : null}
          </Suspense>
        )}
      </main>

      {showDiscordCard && audit ? (
        <Suspense fallback={MODAL_LOADING_FALLBACK}>
          <LazyDiscordCardModal
            audit={audit}
            skinId={skinId}
            onClose={handleCloseDiscord}
          />
        </Suspense>
      ) : null}
      {showSupportModal ? (
        <Suspense fallback={MODAL_LOADING_FALLBACK}>
          <LazySupportReportModal onClose={handleCloseSupport} />
        </Suspense>
      ) : null}
      {showUpdateModal ? (
        <Suspense fallback={MODAL_LOADING_FALLBACK}>
          <LazyUpdateModal
            initialInfo={updateInfo}
            onClose={handleCloseUpdates}
          />
        </Suspense>
      ) : null}
    </div>
  );
}

export default App;

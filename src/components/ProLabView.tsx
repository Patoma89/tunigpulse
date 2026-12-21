import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Activity,
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  Cpu,
  ExternalLink,
  FileCode2,
  FlaskConical,
  Gamepad2,
  HardDrive,
  Info,
  ListChecks,
  Loader2,
  MemoryStick,
  MonitorPlay,
  Radio,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  ShieldCheck,
  Trash2,
  Usb,
  Zap,
} from "lucide-react";
import {
  analyzeZentimings,
  clearZentimingsAnalysis,
  launchZentimings,
  revertRollbackEntry,
  scanProLab,
  toggleProlabHags,
  toggleProlabHddSpindown,
  toggleProlabIniMode,
  toggleProlabPciMsi,
  toggleProlabWpbtBlock,
} from "../lib/tauri";
import type {
  NavTabId,
  ProLabScanReport,
  SystemProfile,
  ZenTimingsAnalysis,
} from "../types/system";

interface ProLabViewProps {
  profile: SystemProfile | null;
  isAdmin: boolean;
  onAfterChange?: () => void;
  onNavigateTab?: (tab: NavTabId) => void;
}

type ProSubTab = "roadmap" | "forensics" | "gpu_stream" | "zentimings_bios";

interface ZenFormState {
  mclk: string;
  uclk: string;
  fclk: string;
  tcl: string;
  trcd: string;
  trp: string;
  tras: string;
  trc: string;
  trfc: string;
  trefi: string;
  vsoc: string;
  vdd: string;
  gdm: string;
  powerDown: string;
  mcr: string;
}

const EMPTY_ZEN_FORM: ZenFormState = {
  mclk: "",
  uclk: "",
  fclk: "",
  tcl: "",
  trcd: "",
  trp: "",
  tras: "",
  trc: "",
  trfc: "",
  trefi: "",
  vsoc: "",
  vdd: "",
  gdm: "",
  powerDown: "",
  mcr: "",
};

function severityBadge(severity: string) {
  switch (severity) {
    case "critical":
      return "bg-rose-500/15 text-rose-300 border-rose-500/30";
    case "warning":
      return "bg-amber-500/15 text-amber-300 border-amber-500/30";
    case "optimal":
      return "bg-emerald-500/15 text-emerald-300 border-emerald-500/30";
    default:
      return "bg-sky-500/15 text-sky-300 border-sky-500/30";
  }
}

export function ProLabView({
  profile,
  isAdmin,
  onAfterChange,
  onNavigateTab,
}: ProLabViewProps) {
  const [subTab, setSubTab] = useState<ProSubTab>("roadmap");
  const [report, setReport] = useState<ProLabScanReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<{ ok: boolean; msg: string } | null>(null);

  const [zenForm, setZenForm] = useState<ZenFormState>(EMPTY_ZEN_FORM);
  const [zenRawText, setZenRawText] = useState("");
  const [zenResult, setZenResult] = useState<ZenTimingsAnalysis | null>(null);

  const loadReport = useCallback(async (forceRefresh = false) => {
    setLoading(true);
    try {
      const res = await scanProLab(forceRefresh);
      setReport(res);
      setZenResult(res.biosRam.savedZenAnalysis);
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadReport(false);
  }, [loadReport]);

  const runAction = async (
    actionKey: string,
    fn: () => Promise<string>,
    refreshAudit = true
  ) => {
    if (busyAction) return;
    setBusyAction(actionKey);
    setFeedback(null);
    try {
      const msg = await fn();
      setFeedback({ ok: true, msg });
      await loadReport(true);
      if (refreshAudit) onAfterChange?.();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setBusyAction(null);
    }
  };

  const handleLaunchZentimings = async () => {
    if (busyAction) return;
    setBusyAction("launch_zen");
    setFeedback(null);
    try {
      const msg = await launchZentimings();
      setFeedback({ ok: true, msg });
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setBusyAction(null);
    }
  };

  const handleAnalyzeZen = async () => {
    if (busyAction) return;
    const parts: string[] = [];
    if (zenForm.mclk.trim()) parts.push(`MCLK: ${zenForm.mclk.trim()}`);
    if (zenForm.uclk.trim()) parts.push(`UCLK: ${zenForm.uclk.trim()}`);
    if (zenForm.fclk.trim()) parts.push(`FCLK: ${zenForm.fclk.trim()}`);
    if (zenForm.tcl.trim()) parts.push(`tCL: ${zenForm.tcl.trim()}`);
    if (zenForm.trcd.trim()) parts.push(`tRCD: ${zenForm.trcd.trim()}`);
    if (zenForm.trp.trim()) parts.push(`tRP: ${zenForm.trp.trim()}`);
    if (zenForm.tras.trim()) parts.push(`tRAS: ${zenForm.tras.trim()}`);
    if (zenForm.trc.trim()) parts.push(`tRC: ${zenForm.trc.trim()}`);
    if (zenForm.trfc.trim()) parts.push(`tRFC: ${zenForm.trfc.trim()}`);
    if (zenForm.trefi.trim()) parts.push(`tREFI: ${zenForm.trefi.trim()}`);
    if (zenForm.vsoc.trim()) parts.push(`VSOC: ${zenForm.vsoc.trim()}`);
    if (zenForm.vdd.trim()) parts.push(`VDD: ${zenForm.vdd.trim()}`);
    if (zenForm.gdm.trim()) parts.push(`GDM: ${zenForm.gdm.trim()}`);
    if (zenForm.powerDown.trim()) parts.push(`PowerDown: ${zenForm.powerDown.trim()}`);
    if (zenForm.mcr.trim()) parts.push(`MCR: ${zenForm.mcr.trim()}`);

    const combined = [parts.join(" | "), zenRawText.trim()].filter(Boolean).join("\n");
    if (!combined) {
      setFeedback({
        ok: false,
        msg: "Ingresá valores en los campos rápidos o pegá el reporte de ZenTimings para evaluarlo.",
      });
      return;
    }

    setBusyAction("zen_analyze");
    setFeedback(null);
    try {
      const analysis = await analyzeZentimings(combined);
      setZenResult(analysis);
      setFeedback({
        ok: true,
        msg: `Análisis ZenTimings guardado (${analysis.findings.length} evaluaciones).`,
      });
      await loadReport();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setBusyAction(null);
    }
  };

  const handleClearZen = async () => {
    if (busyAction) return;
    setBusyAction("zen_clear");
    try {
      await clearZentimingsAnalysis();
      setZenResult(null);
      setZenForm(EMPTY_ZEN_FORM);
      setZenRawText("");
      setFeedback({ ok: true, msg: "Análisis ZenTimings guardado eliminado." });
      await loadReport();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setBusyAction(null);
    }
  };

  const handleRoadmapNavigate = (targetTab: string | null) => {
    if (!targetTab) return;
    if (targetTab.startsWith("prolab:")) {
      const sub = targetTab.slice("prolab:".length) as ProSubTab;
      setSubTab(sub);
      return;
    }
    onNavigateTab?.(targetTab as NavTabId);
  };

  const roadmapStats = useMemo(() => {
    if (!report) return { total: 0, done: 0, attention: 0 };
    let done = 0;
    let attention = 0;
    for (const s of report.roadmapSteps) {
      if (s.status === "done") done += 1;
      else if (s.status === "attention") attention += 1;
    }
    return { total: report.roadmapSteps.length, done, attention };
  }, [report]);

  const isLaptop = profile?.os.chassis === "laptop";

  return (
    <div className="space-y-6">
      {/* Top Hero / Summary Bar */}
      <div className="glass-panel rounded-2xl p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-start gap-3">
          <div className="p-2.5 rounded-xl bg-cyan-500/15 border border-cyan-500/25">
            <FlaskConical className="w-5 h-5 text-cyan-400" />
          </div>
          <div>
            <h3 className="text-sm font-bold text-white">
              Laboratorio Pro: Auditoría Forense, GPU/Streaming & ZenTimings
            </h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              {profile
                ? `${profile.cpu.name} · ${profile.motherboard.manufacturer} ${profile.motherboard.product} · BIOS ${profile.motherboard.biosVersion}`
                : "Analizando plataforma..."}
            </p>
            <div className="flex flex-wrap items-center gap-2 mt-2 text-[11px]">
              <span
                className={`px-2 py-0.5 rounded-lg border font-medium ${
                  isAdmin
                    ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                    : "bg-amber-500/15 text-amber-300 border-amber-500/30"
                }`}
              >
                {isAdmin ? "Privilegios Admin Activos" : "Modo Estándar (algunos switches requieren Admin)"}
              </span>
              {report && (
                <>
                  <span
                    className={`px-2 py-0.5 rounded-lg border font-medium ${
                      report.stability.wheaErrorCount === 0 &&
                      report.stability.nvlddmkmResetCount === 0
                        ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                        : "bg-rose-500/15 text-rose-300 border-rose-500/30"
                    }`}
                  >
                    7d WHEA: {report.stability.wheaErrorCount} · nvlddmkm: {report.stability.nvlddmkmResetCount}
                  </span>
                  <span
                    className={`px-2 py-0.5 rounded-lg border font-medium ${
                      report.wpbt.disableWpbtExecution
                        ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                        : "bg-zinc-500/15 text-zinc-300 border-white/10"
                    }`}
                  >
                    WPBT OEM: {report.wpbt.disableWpbtExecution ? "Bloqueado" : "Estándar"}
                  </span>
                  <span className="px-2 py-0.5 rounded-lg border bg-cyan-500/10 text-cyan-300 border-cyan-500/25 font-medium">
                    Streaming:{" "}
                    {report.streamingGpu.detectedStreamingApps.length > 0
                      ? report.streamingGpu.detectedStreamingApps.join(", ")
                      : "No detectado"}
                  </span>
                </>
              )}
            </div>
          </div>
        </div>

        <button
          disabled={loading}
          onClick={() => void loadReport(true)}
          className="px-3.5 py-2 rounded-xl bg-white/5 hover:bg-white/10 disabled:opacity-50 text-zinc-200 text-xs font-semibold border border-white/10 flex items-center gap-2 cursor-pointer"
        >
          <span className={loading ? "inline-flex animate-spin" : "inline-flex"}>
            <RefreshCw className="w-3.5 h-3.5 text-cyan-400" />
          </span>
          Re-escanear Lab
        </button>
      </div>

      {/* Sub-Tabs */}
      <div className="flex flex-wrap gap-2">
        <button
          onClick={() => setSubTab("roadmap")}
          className={`px-4 py-2 rounded-xl text-xs font-semibold border transition-colors cursor-pointer flex items-center gap-2 ${
            subTab === "roadmap"
              ? "bg-cyan-500/20 text-cyan-200 border-cyan-500/40"
              : "bg-white/[0.03] text-zinc-400 hover:text-zinc-200 border-white/8"
          }`}
        >
          <ListChecks className="w-3.5 h-3.5" />
          Plan 0 a 100
          {report && (
            <span className="px-1.5 py-0.5 rounded-md bg-cyan-500/20 text-cyan-200 text-[10px] font-bold">
              {report.roadmapScorePercent}%
            </span>
          )}
        </button>
        <button
          onClick={() => setSubTab("forensics")}
          className={`px-4 py-2 rounded-xl text-xs font-semibold border transition-colors cursor-pointer flex items-center gap-2 ${
            subTab === "forensics"
              ? "bg-cyan-500/20 text-cyan-200 border-cyan-500/40"
              : "bg-white/[0.03] text-zinc-400 hover:text-zinc-200 border-white/8"
          }`}
        >
          <Activity className="w-3.5 h-3.5" />
          Auditoría Forense
        </button>
        <button
          onClick={() => setSubTab("gpu_stream")}
          className={`px-4 py-2 rounded-xl text-xs font-semibold border transition-colors cursor-pointer flex items-center gap-2 ${
            subTab === "gpu_stream"
              ? "bg-cyan-500/20 text-cyan-200 border-cyan-500/40"
              : "bg-white/[0.03] text-zinc-400 hover:text-zinc-200 border-white/8"
          }`}
        >
          <MonitorPlay className="w-3.5 h-3.5" />
          GPU & Streaming Lab
        </button>
        <button
          onClick={() => setSubTab("zentimings_bios")}
          className={`px-4 py-2 rounded-xl text-xs font-semibold border transition-colors cursor-pointer flex items-center gap-2 ${
            subTab === "zentimings_bios"
              ? "bg-cyan-500/20 text-cyan-200 border-cyan-500/40"
              : "bg-white/[0.03] text-zinc-400 hover:text-zinc-200 border-white/8"
          }`}
        >
          <MemoryStick className="w-3.5 h-3.5" />
          ZenTimings & BIOS Lab
        </button>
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

      {loading && !report ? (
        <div className="glass-panel rounded-2xl p-8 flex items-center gap-3 text-xs text-zinc-400">
          <span className="inline-flex animate-spin">
            <Loader2 className="w-4 h-4 text-cyan-400" />
          </span>
          Ejecutando diagnóstico forense de hardware, interrupciones PCIe, eventos WHEA y GPU...
        </div>
      ) : (
        report && (
          <>
            {/* SUB-TAB 0: PLAN 0 A 100 */}
            {subTab === "roadmap" && (
              <div className="space-y-4">
                <section className="glass-panel rounded-2xl p-5 space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <h4 className="text-sm font-bold text-white flex items-center gap-2">
                        <ListChecks className="w-4 h-4 text-cyan-400" />
                        Hoja de Ruta Guiada: Optimización de 0 a 100
                      </h4>
                      <p className="text-xs text-zinc-400 mt-1">
                        Checklist en vivo que audita tu PC desde respaldo y estabilidad hasta BIOS, PCIe MSI, GPU/Streaming y almacenamiento mixto, con acceso directo a cada ajuste.
                      </p>
                    </div>
                    <div className="flex items-center gap-3 text-xs">
                      <span className="px-2.5 py-1 rounded-lg bg-emerald-500/15 text-emerald-300 border border-emerald-500/30 font-semibold">
                        Listos: {roadmapStats.done}/{roadmapStats.total}
                      </span>
                      <span className="px-2.5 py-1 rounded-lg bg-amber-500/15 text-amber-300 border border-amber-500/30 font-semibold">
                        Pendientes: {roadmapStats.attention}
                      </span>
                    </div>
                  </div>
                  <div className="h-2 rounded-full bg-zinc-800 overflow-hidden">
                    <div
                      className="h-full rounded-full bg-gradient-to-r from-cyan-400 to-emerald-400 transition-all duration-500"
                      style={{ width: `${report.roadmapScorePercent}%` }}
                    />
                  </div>
                </section>

                <div className="space-y-2.5">
                  {report.roadmapSteps.map((step) => {
                    const statusStyle =
                      step.status === "done"
                        ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                        : step.status === "attention"
                        ? "bg-amber-500/15 text-amber-300 border-amber-500/30"
                        : "bg-sky-500/15 text-sky-300 border-sky-500/30";
                    const statusLabel =
                      step.status === "done"
                        ? "Listo"
                        : step.status === "attention"
                        ? "Pendiente"
                        : "Opcional";
                    return (
                      <div
                        key={step.id}
                        className="tp-list-item glass-panel rounded-2xl p-4 flex flex-wrap items-center justify-between gap-3"
                      >
                        <div className="space-y-1 min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-[10px] font-mono uppercase tracking-wider px-2 py-0.5 rounded bg-white/5 text-cyan-300 border border-white/10">
                              {step.phase}
                            </span>
                            <span className={`text-[10px] font-semibold px-2 py-0.5 rounded border ${statusStyle}`}>
                              {statusLabel}
                            </span>
                            <h5 className="text-xs font-bold text-white">{step.title}</h5>
                          </div>
                          <p className="text-xs text-zinc-400">{step.detail}</p>
                        </div>
                        {step.targetTab && step.actionLabel && (
                          <button
                            onClick={() => handleRoadmapNavigate(step.targetTab)}
                            className="px-3 py-1.5 rounded-xl bg-cyan-500/15 hover:bg-cyan-500/25 text-cyan-200 text-xs font-semibold border border-cyan-500/30 flex items-center gap-1.5 cursor-pointer shrink-0"
                          >
                            {step.actionLabel}
                            <ArrowRight className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            )}

            {/* SUB-TAB 1: AUDITORÍA FORENSE */}
            {subTab === "forensics" && (
              <div className="space-y-4">
                {/* Row 1: WPBT Blocker + Mixed Storage */}
                <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
                  {/* WPBT / Armoury Crate Card */}
                  <section className="glass-panel rounded-2xl p-5 space-y-3">
                    <div className="flex items-start justify-between gap-3">
                      <div>
                        <h4 className="text-sm font-bold text-white flex items-center gap-2">
                          <ShieldCheck className="w-4 h-4 text-cyan-400" />
                          Bloqueo WPBT OEM (Armoury Crate sin BIOS)
                        </h4>
                        <p className="text-xs text-zinc-400 mt-1">
                          Usa la clave oficial <code className="text-cyan-300">DisableWpbtExecution = 1</code> para impedir que la motherboard inyecte servicios OEM residentes al arrancar, sin entrar a la BIOS.
                        </p>
                      </div>
                      <button
                        disabled={busyAction !== null}
                        onClick={() =>
                          void runAction("wpbt", () =>
                            toggleProlabWpbtBlock(!report.wpbt.disableWpbtExecution)
                          )
                        }
                        className={`px-3 py-1.5 rounded-xl text-xs font-bold border cursor-pointer shrink-0 transition-colors ${
                          report.wpbt.disableWpbtExecution
                            ? "bg-emerald-500/15 text-emerald-200 border-emerald-500/35 hover:bg-emerald-500/25"
                            : "bg-cyan-500 text-slate-950 border-cyan-400 hover:bg-cyan-400"
                        }`}
                      >
                        {busyAction === "wpbt"
                          ? "Aplicando..."
                          : report.wpbt.disableWpbtExecution
                          ? "WPBT Bloqueado (Revertir)"
                          : "Bloquear WPBT"}
                      </button>
                    </div>

                    {report.wpbt.detectedOemInjectors.length === 0 ? (
                      <div className="rounded-xl bg-emerald-500/10 border border-emerald-500/20 p-3 text-xs text-emerald-200">
                        No se detectaron servicios ni binarios activos de Armoury Crate / OEM residentes.
                      </div>
                    ) : (
                      <div className="space-y-1.5">
                        {report.wpbt.detectedOemInjectors.map((item) => (
                          <div
                            key={`${item.kind}-${item.name}`}
                            className="flex items-center justify-between text-xs rounded-xl bg-white/[0.03] border border-white/6 px-3 py-2"
                          >
                            <div>
                              <span className="font-semibold text-white">{item.name}</span>
                              <span className="text-zinc-500 ml-2">({item.kind})</span>
                            </div>
                            <span
                              className={`px-2 py-0.5 rounded-md text-[11px] font-medium ${
                                item.running
                                  ? "bg-amber-500/15 text-amber-300"
                                  : "bg-white/5 text-zinc-400"
                              }`}
                            >
                              {item.status}
                            </span>
                          </div>
                        ))}
                      </div>
                    )}
                  </section>

                  {/* Mixed Storage & HDD Spin-Down */}
                  <section className="glass-panel rounded-2xl p-5 space-y-3">
                    <div className="flex items-start justify-between gap-3">
                      <div>
                        <h4 className="text-sm font-bold text-white flex items-center gap-2">
                          <HardDrive className="w-4 h-4 text-sky-400" />
                          Almacenamiento Mixto & Spin-Down HDD
                        </h4>
                        <p className="text-xs text-zinc-400 mt-1">
                          Evita que Windows duerma los platos del HDD mecánico (freeze de 2-3s al consultar unidades) y valida TRIM + Pagefile.
                        </p>
                      </div>
                      <button
                        disabled={busyAction !== null || isLaptop}
                        onClick={() =>
                          void runAction("hdd", () =>
                            toggleProlabHddSpindown(report.storage.hddSpindownAcSecs !== 0)
                          )
                        }
                        className={`px-3 py-1.5 rounded-xl text-xs font-bold border cursor-pointer shrink-0 disabled:opacity-50 ${
                          report.storage.hddSpindownAcSecs === 0
                            ? "bg-emerald-500/15 text-emerald-200 border-emerald-500/35 hover:bg-emerald-500/25"
                            : "bg-cyan-500 text-slate-950 border-cyan-400 hover:bg-cyan-400"
                        }`}
                      >
                        {busyAction === "hdd"
                          ? "Aplicando..."
                          : isLaptop
                          ? "Bloqueado (Notebook)"
                          : report.storage.hddSpindownAcSecs === 0
                          ? "Spin-Down OFF (Revertir)"
                          : "Desactivar Spin-Down"}
                      </button>
                    </div>

                    <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 text-xs">
                      <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
                        <span className="text-zinc-500 block text-[11px]">Unidades</span>
                        <span className="font-semibold text-white">
                          {report.storage.nvmeCount} NVMe · {report.storage.sataSsdCount} SSD · {report.storage.hddCount} HDD
                        </span>
                      </div>
                      <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
                        <span className="text-zinc-500 block text-[11px]">HDD Spin-Down</span>
                        <span
                          className={`font-semibold ${
                            report.storage.hddSpindownAcSecs === 0
                              ? "text-emerald-300"
                              : "text-amber-300"
                          }`}
                        >
                          {report.storage.hddSpindownAcSecs === null
                            ? "N/D"
                            : report.storage.hddSpindownAcSecs === 0
                            ? "Nunca (0s)"
                            : `${Math.round(report.storage.hddSpindownAcSecs / 60)} min`}
                        </span>
                      </div>
                      <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
                        <span className="text-zinc-500 block text-[11px]">TRIM NTFS</span>
                        <span
                          className={`font-semibold ${
                            report.storage.trimEnabled ? "text-emerald-300" : "text-amber-300"
                          }`}
                        >
                          {report.storage.trimEnabled === null
                            ? "N/D"
                            : report.storage.trimEnabled
                            ? "Activo"
                            : "Desactivado"}
                        </span>
                      </div>
                      <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
                        <span className="text-zinc-500 block text-[11px]">Pagefile</span>
                        <span
                          className={`font-semibold ${
                            report.storage.pagefileOnHdd ? "text-rose-300" : "text-emerald-300"
                          }`}
                        >
                          {report.storage.pagefileOnHdd
                            ? "En HDD (Mover)"
                            : report.storage.pagefileLocations.join(", ") || "Admin. Sistema"}
                        </span>
                      </div>
                    </div>
                  </section>
                </div>

                {/* Row 2: Stability Radar (WHEA / nvlddmkm / GamingServices) */}
                <section className="glass-panel rounded-2xl p-5 space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <h4 className="text-sm font-bold text-white flex items-center gap-2">
                      <Radio className="w-4 h-4 text-rose-400" />
                      Radar de Estabilidad Silenciosa (Últimos {report.stability.windowDays} días)
                    </h4>
                    <div className="flex flex-wrap gap-2 text-[11px]">
                      <span className="px-2.5 py-0.5 rounded-lg bg-white/5 border border-white/10 text-zinc-200">
                        WHEA-Logger: <strong>{report.stability.wheaErrorCount}</strong>
                      </span>
                      <span className="px-2.5 py-0.5 rounded-lg bg-white/5 border border-white/10 text-zinc-200">
                        nvlddmkm / Display: <strong>{report.stability.nvlddmkmResetCount}</strong>
                      </span>
                      <span className="px-2.5 py-0.5 rounded-lg bg-white/5 border border-white/10 text-zinc-200">
                        GamingServices/Xbox: <strong>{report.stability.gamingServicesErrorCount}</strong>
                      </span>
                    </div>
                  </div>
                  {report.stability.recentEvents.length === 0 ? (
                    <div className="rounded-xl bg-emerald-500/10 border border-emerald-500/20 p-3 text-xs text-emerald-200">
                      0 errores WHEA de hardware, 0 resets de driver gráfico y 0 fallos de GamingServices en los últimos 7 días.
                    </div>
                  ) : (
                    <div className="space-y-2 max-h-56 overflow-y-auto pr-1">
                      {report.stability.recentEvents.map((ev, idx) => (
                        <div
                          key={`${ev.timestamp}-${ev.eventId}-${idx}`}
                          className="rounded-xl bg-white/[0.03] border border-white/6 p-3 text-xs space-y-1"
                        >
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <span className="font-semibold text-amber-300">
                              {ev.provider} (ID {ev.eventId}) · {ev.level}
                            </span>
                            <span className="text-[11px] font-mono text-zinc-400">
                              {ev.timestamp}
                            </span>
                          </div>
                          <p className="text-zinc-300 text-[11px]">{ev.summary}</p>
                        </div>
                      ))}
                    </div>
                  )}
                </section>

                {/* Row 3: PCI MSI Mode + USB Topology + Utility Guards */}
                <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
                  <section className="glass-panel rounded-2xl p-5 space-y-3">
                    <h4 className="text-sm font-bold text-white flex items-center gap-2">
                      <Zap className="w-4 h-4 text-amber-400" />
                      Modo MSI (Interrupciones PCIe sin IRQ compartido)
                    </h4>
                    <div className="space-y-1.5">
                      {report.msiDevices.length === 0 ? (
                        <p className="text-xs text-zinc-400">
                          No se detectaron dispositivos PCIe enumerados.
                        </p>
                      ) : (
                        report.msiDevices.map((dev) => {
                          const busyKey = `msi_${dev.pnpInstanceId}`;
                          const isEnabled = dev.msiSupported === true;
                          return (
                            <div
                              key={dev.pnpInstanceId}
                              className="tp-list-item flex items-center justify-between gap-2 rounded-xl bg-white/[0.03] border border-white/6 px-3 py-2 text-xs"
                            >
                              <div className="min-w-0">
                                <span className="text-white font-medium block truncate">
                                  {dev.deviceName}
                                </span>
                                <span className="text-[10px] text-zinc-500 font-mono block truncate">
                                  {dev.category} · {dev.pnpInstanceId}
                                </span>
                              </div>
                              <div className="flex items-center gap-2 shrink-0">
                                <span
                                  className={`px-2 py-0.5 rounded-md text-[11px] font-semibold ${
                                    isEnabled
                                      ? "bg-emerald-500/15 text-emerald-300"
                                      : dev.msiSupported === false
                                      ? "bg-amber-500/15 text-amber-300"
                                      : "bg-white/5 text-zinc-400"
                                  }`}
                                >
                                  {isEnabled
                                    ? "MSI ON"
                                    : dev.msiSupported === false
                                    ? "Line-IRQ (OFF)"
                                    : "N/D"}
                                </span>
                                <button
                                  disabled={busyAction !== null || !isAdmin}
                                  title={!isAdmin ? "Requiere ejecutar como Administrador" : undefined}
                                  onClick={() =>
                                    void runAction(busyKey, () =>
                                      toggleProlabPciMsi(
                                        dev.pnpInstanceId,
                                        dev.deviceName,
                                        !isEnabled
                                      )
                                    )
                                  }
                                  className={`px-2.5 py-1 rounded-lg text-[11px] font-bold border cursor-pointer disabled:opacity-45 flex items-center gap-1 ${
                                    isEnabled
                                      ? "bg-white/5 hover:bg-white/10 text-zinc-300 border-white/10"
                                      : "bg-cyan-500 hover:bg-cyan-400 text-slate-950 border-cyan-400"
                                  }`}
                                >
                                  {dev.hasRollback && <RotateCcw className="w-3 h-3" />}
                                  {busyAction === busyKey
                                    ? "..."
                                    : isEnabled
                                    ? dev.hasRollback
                                      ? "Revertir"
                                      : "Pasar a OFF"
                                    : "Activar MSI"}
                                </button>
                              </div>
                            </div>
                          );
                        })
                      )}
                    </div>
                  </section>

                  <section className="glass-panel rounded-2xl p-5 space-y-3">
                    <div className="flex items-start justify-between gap-3">
                      <div>
                        <h4 className="text-sm font-bold text-white flex items-center gap-2">
                          <FileCode2 className="w-4 h-4 text-violet-400" />
                          Guardias de Utilidades & Modo Edición .ini
                        </h4>
                        <p className="text-xs text-zinc-400 mt-1">
                          Protege <code className="text-cyan-300">cbdhsvc</code> (Win+Shift+S), Game Pass y muestra extensiones/AppData para editar configs <code className="text-cyan-300">.ini</code> sin errores <code className="text-zinc-300">.ini.txt</code>.
                        </p>
                      </div>
                      <button
                        disabled={busyAction !== null}
                        onClick={() =>
                          void runAction(
                            "ini_mode",
                            () => toggleProlabIniMode(!report.utilityGuards.fileExtensionsVisible),
                            false
                          )
                        }
                        className={`px-3 py-1.5 rounded-xl text-xs font-bold border cursor-pointer shrink-0 ${
                          report.utilityGuards.fileExtensionsVisible
                            ? "bg-emerald-500/15 text-emerald-200 border-emerald-500/35"
                            : "bg-cyan-500 text-slate-950 border-cyan-400 hover:bg-cyan-400"
                        }`}
                      >
                        {busyAction === "ini_mode"
                          ? "Aplicando..."
                          : report.utilityGuards.fileExtensionsVisible
                          ? "Modo .ini Activo"
                          : "Activar Modo .ini"}
                      </button>
                    </div>

                    <div className="grid grid-cols-3 gap-2 text-xs">
                      <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
                        <span className="text-zinc-500 block text-[11px]">Portapapeles (Recortes)</span>
                        <span
                          className={`font-semibold ${
                            report.utilityGuards.clipboardServiceOk
                              ? "text-emerald-300"
                              : "text-rose-300"
                          }`}
                        >
                          {report.utilityGuards.clipboardServiceOk ? "cbdhsvc OK" : "Deshabilitado"}
                        </span>
                      </div>
                      <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
                        <span className="text-zinc-500 block text-[11px]">Game Pass Svcs</span>
                        <span
                          className={`font-semibold ${
                            report.utilityGuards.gamePassServicesOk
                              ? "text-emerald-300"
                              : "text-amber-300"
                          }`}
                        >
                          {report.utilityGuards.gamePassServicesOk ? "Activos OK" : "Revisar"}
                        </span>
                      </div>
                      <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
                        <span className="text-zinc-500 block text-[11px]">Extensiones</span>
                        <span
                          className={`font-semibold ${
                            report.utilityGuards.fileExtensionsVisible
                              ? "text-emerald-300"
                              : "text-zinc-300"
                          }`}
                        >
                          {report.utilityGuards.fileExtensionsVisible ? "Visibles" : "Ocultas"}
                        </span>
                      </div>
                    </div>

                    <div className="pt-2 border-t border-white/8 space-y-1.5">
                      <span className="text-[11px] text-zinc-400 font-semibold flex items-center gap-1.5">
                        <Usb className="w-3.5 h-3.5 text-cyan-400" />
                        Controladoras USB detectadas (en AM5 preferir puertos directos al CPU para mouse/receptor)
                      </span>
                      <div className="space-y-1 max-h-28 overflow-y-auto">
                        {report.usbControllers.map((u, i) => (
                          <div
                            key={`${u.name}-${i}`}
                            className="text-[11px] flex items-center justify-between rounded-lg bg-white/[0.02] px-2.5 py-1 text-zinc-300"
                          >
                            <span className="truncate">{u.name}</span>
                            <span className="text-zinc-500 ml-2 shrink-0">{u.status}</span>
                          </div>
                        ))}
                      </div>
                    </div>
                  </section>
                </div>
              </div>
            )}

            {/* SUB-TAB 2: GPU & STREAMING LAB */}
            {subTab === "gpu_stream" && (
              <div className="space-y-4">
                <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
                  {/* Live GPU & Multimonitor Idle Audit */}
                  <section className="glass-panel rounded-2xl p-5 space-y-3">
                    <h4 className="text-sm font-bold text-white flex items-center gap-2">
                      <Cpu className="w-4 h-4 text-emerald-400" />
                      Telemetría GPU & Bug Multimonitor en Reposo
                    </h4>
                    <p className="text-xs text-zinc-300 font-semibold">
                      {report.streamingGpu.gpuName ?? "GPU no detectada"}
                    </p>
                    <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5 text-xs">
                      <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
                        <span className="text-zinc-500 block text-[11px]">Consumo / Límite</span>
                        <span className="font-semibold text-white">
                          {report.streamingGpu.gpuIdlePowerW !== null
                            ? `${report.streamingGpu.gpuIdlePowerW}W`
                            : "N/D"}{" "}
                          {report.streamingGpu.gpuPowerLimitW !== null
                            ? `/ ${report.streamingGpu.gpuPowerLimitW}W`
                            : ""}
                        </span>
                      </div>
                      <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
                        <span className="text-zinc-500 block text-[11px]">Core / Mem Clock</span>
                        <span className="font-semibold text-white">
                          {report.streamingGpu.gpuCoreClockMhz ?? "N/D"} /{" "}
                          {report.streamingGpu.gpuMemClockMhz ?? "N/D"} MHz
                        </span>
                      </div>
                      <div className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5">
                        <span className="text-zinc-500 block text-[11px]">Temp / Carga</span>
                        <span className="font-semibold text-white">
                          {report.streamingGpu.gpuTempC !== null
                            ? `${report.streamingGpu.gpuTempC}°C`
                            : "N/D"}{" "}
                          · {report.streamingGpu.gpuUtilPercent ?? "N/D"}%
                        </span>
                      </div>
                    </div>

                    {report.streamingGpu.multimonitorIdlePowerWarning && (
                      <div className="rounded-xl bg-amber-500/15 border border-amber-500/35 p-3 text-xs text-amber-100 flex items-start gap-2">
                        <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
                        <span>
                          Consumo alto en reposo con múltiples monitores ({report.streamingGpu.gpuIdlePowerW}W). En serie RTX 30 esto suele pasar cuando el clock de VRAM queda trabado en estado P0; verificá el modo de energía Normal en Panel NVIDIA o usá Multi-Display Power Saver.
                        </span>
                      </div>
                    )}

                    {report.streamingGpu.undervoltGuidance && (
                      <div className="rounded-xl bg-cyan-500/10 border border-cyan-500/25 p-3 text-xs text-cyan-100">
                        <strong className="block text-cyan-300 mb-1">Guía de Undervolt recomendada:</strong>
                        {report.streamingGpu.undervoltGuidance}
                      </div>
                    )}
                  </section>

                  {/* HAGS & Streaming Composer Card */}
                  <section className="glass-panel rounded-2xl p-5 space-y-3">
                    <div className="flex items-start justify-between gap-3">
                      <div>
                        <h4 className="text-sm font-bold text-white flex items-center gap-2">
                          <Gamepad2 className="w-4 h-4 text-cyan-400" />
                          HAGS (GPU Scheduling) & Streaming Single-PC
                        </h4>
                        <p className="text-xs text-zinc-400 mt-1">
                          Estado actual:{" "}
                          <strong className="text-white">
                            {report.streamingGpu.hagsEnabled === null
                              ? "Default Windows"
                              : report.streamingGpu.hagsEnabled
                              ? "ON (HwSchMode=2)"
                              : "OFF (HwSchMode=1)"}
                          </strong>
                        </p>
                      </div>
                      <div className="flex items-center gap-2 shrink-0">
                        <button
                          disabled={busyAction !== null}
                          onClick={() =>
                            void runAction("hags", () =>
                              toggleProlabHags(!(report.streamingGpu.hagsEnabled ?? false))
                            )
                          }
                          className="px-3 py-1.5 rounded-xl bg-cyan-500 hover:bg-cyan-400 text-slate-950 text-xs font-bold cursor-pointer"
                        >
                          {busyAction === "hags"
                            ? "Aplicando..."
                            : report.streamingGpu.hagsEnabled
                            ? "Pasar HAGS a OFF"
                            : "Pasar HAGS a ON"}
                        </button>
                        {report.streamingGpu.hagsHasRollback && (
                          <button
                            disabled={busyAction !== null}
                            onClick={() =>
                              void runAction("hags_rb", () =>
                                revertRollbackEntry("prolab_hags_toggle")
                              )
                            }
                            title="Revertir HAGS"
                            className="p-1.5 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-300 border border-white/10 cursor-pointer"
                          >
                            <RotateCcw className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>
                    </div>

                    <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3 text-xs text-zinc-200">
                      {report.streamingGpu.hagsRecommendation}
                    </div>

                    <div className="space-y-1.5 text-xs">
                      <div className="flex flex-wrap gap-2">
                        <span className="px-2.5 py-1 rounded-lg bg-white/5 border border-white/10 text-zinc-300">
                          Apps Streaming:{" "}
                          <strong>
                            {report.streamingGpu.detectedStreamingApps.length > 0
                              ? report.streamingGpu.detectedStreamingApps.join(", ")
                              : "Ninguna detectada"}
                          </strong>
                        </span>
                        <span className="px-2.5 py-1 rounded-lg bg-white/5 border border-white/10 text-zinc-300">
                          Displays/Cooler:{" "}
                          <strong>
                            {report.streamingGpu.detectedCoolerDisplays.length > 0
                              ? report.streamingGpu.detectedCoolerDisplays.join(", ")
                              : "Ninguno"}
                          </strong>
                        </span>
                      </div>

                      {report.streamingGpu.afterburnerDetected && (
                        <div
                          className={`rounded-xl p-3 border text-xs ${
                            report.streamingGpu.afterburnerPowerPollingWarning
                              ? "bg-amber-500/15 border-amber-500/35 text-amber-100"
                              : "bg-emerald-500/10 border-emerald-500/20 text-emerald-200"
                          }`}
                        >
                          {report.streamingGpu.afterburnerPowerPollingWarning
                            ? "MSI Afterburner detectado con monitoreo de Power activo: desactivar la consulta continua de 'GPU Power' evita micro-stutters por NVAPI."
                            : "MSI Afterburner detectado sin alerta de sondeo de Power en su configuración."}
                        </div>
                      )}
                    </div>
                  </section>
                </div>

                <section className="glass-panel rounded-2xl p-5 space-y-2">
                  <h4 className="text-sm font-bold text-white flex items-center gap-2">
                    <Info className="w-4 h-4 text-sky-400" />
                    Estrategia de Sincronización & Margen GPU
                  </h4>
                  <p className="text-xs text-zinc-300 leading-relaxed">
                    {report.streamingGpu.syncGuidance}
                  </p>
                </section>
              </div>
            )}

            {/* SUB-TAB 3: ZENTIMINGS & BIOS LAB */}
            {subTab === "zentimings_bios" && (
              <div className="space-y-4">
                <section className="glass-panel rounded-2xl p-5 space-y-4">
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div>
                      <h4 className="text-sm font-bold text-white flex items-center gap-2">
                        <MemoryStick className="w-4 h-4 text-violet-400" />
                        Evaluador ZenTimings (1:1 vs 1:2, VSOC & Estabilidad Térmica)
                      </h4>
                      <p className="text-xs text-zinc-400 mt-1">
                        Para no meter drivers vulnerables (<code className="text-rose-300">WinRing0</code>) que disparan falsos positivos en Defender o anti-cheats, TunigPulse evalúa los datos exportados o copiados de <strong>ZenTimings</strong> oficial.
                      </p>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <button
                        disabled={busyAction !== null}
                        onClick={() => void handleLaunchZentimings()}
                        className="px-3 py-1.5 rounded-xl bg-white/5 hover:bg-white/10 text-cyan-200 border border-cyan-500/30 text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
                      >
                        <ExternalLink className="w-3.5 h-3.5" />
                        {report.biosRam.zenTimingsPath
                          ? "Abrir ZenTimings"
                          : "Descargar ZenTimings"}
                      </button>
                      {zenResult && (
                        <button
                          disabled={busyAction !== null}
                          onClick={() => void handleClearZen()}
                          className="p-1.5 rounded-xl bg-white/5 hover:bg-rose-500/20 text-zinc-400 hover:text-rose-300 border border-white/10 cursor-pointer"
                          title="Borrar análisis guardado"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      )}
                    </div>
                  </div>

                  {/* Quick numeric inputs */}
                  <div className="grid grid-cols-2 sm:grid-cols-5 lg:grid-cols-8 gap-2 text-xs">
                    {(
                      [
                        ["mclk", "MCLK (MHz)", "3000"],
                        ["uclk", "UCLK (MHz)", "3000"],
                        ["fclk", "FCLK (MHz)", "2000"],
                        ["tcl", "tCL", "30"],
                        ["trcd", "tRCD", "38"],
                        ["trp", "tRP", "38"],
                        ["tras", "tRAS", "76"],
                        ["trc", "tRC", "114"],
                        ["trfc", "tRFC", "500"],
                        ["trefi", "tREFI", "40000"],
                        ["vsoc", "VSOC (V)", "1.24"],
                        ["vdd", "VDD (V)", "1.35"],
                      ] as [keyof ZenFormState, string, string][]
                    ).map(([field, label, ph]) => (
                      <label key={field} className="space-y-1">
                        <span className="text-[11px] text-zinc-400 block">{label}</span>
                        <input
                          type="text"
                          value={zenForm[field]}
                          onChange={(e) =>
                            setZenForm((prev) => ({ ...prev, [field]: e.target.value }))
                          }
                          placeholder={ph}
                          className="w-full rounded-lg bg-slate-950/70 border border-white/10 px-2.5 py-1.5 text-xs text-white placeholder:text-zinc-600 focus:outline-none focus:border-cyan-500/50"
                        />
                      </label>
                    ))}
                    {(
                      [
                        ["gdm", "GDM"],
                        ["powerDown", "PowerDown"],
                        ["mcr", "MCR"],
                      ] as [keyof ZenFormState, string][]
                    ).map(([field, label]) => (
                      <label key={field} className="space-y-1">
                        <span className="text-[11px] text-zinc-400 block">{label}</span>
                        <select
                          value={zenForm[field]}
                          onChange={(e) =>
                            setZenForm((prev) => ({ ...prev, [field]: e.target.value }))
                          }
                          className="w-full rounded-lg bg-slate-950/70 border border-white/10 px-2 py-1.5 text-xs text-white focus:outline-none focus:border-cyan-500/50"
                        >
                          <option value="">--</option>
                          <option value="Enabled">Enabled</option>
                          <option value="Disabled">Disabled</option>
                        </select>
                      </label>
                    ))}
                  </div>

                  <div className="space-y-2">
                    <label className="text-[11px] text-zinc-400 block">
                      O pegá texto libre / exportado de ZenTimings (ej. MCLK: 3000, UCLK: 3000, tREFI: 40000, VSOC: 1.24)
                    </label>
                    <textarea
                      rows={3}
                      value={zenRawText}
                      onChange={(e) => setZenRawText(e.target.value)}
                      placeholder="MCLK: 3000 MHz | UCLK: 3000 MHz | FCLK: 2000 MHz | tCL=30 | tREFI=40000 | VSOC=1.24V | MCR=Disabled | PowerDown=Disabled"
                      className="w-full rounded-xl bg-slate-950/70 border border-white/10 p-3 text-xs text-white font-mono placeholder:text-zinc-600 focus:outline-none focus:border-cyan-500/50"
                    />
                    <div className="flex justify-end">
                      <button
                        disabled={busyAction !== null}
                        onClick={() => void handleAnalyzeZen()}
                        className="px-4 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-50 text-slate-950 text-xs font-bold cursor-pointer"
                      >
                        {busyAction === "zen_analyze"
                          ? "Evaluando..."
                          : "Analizar & Guardar Perfil"}
                      </button>
                    </div>
                  </div>

                  {zenResult && (
                    <div className="pt-3 border-t border-white/8 space-y-3">
                      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                        <span className="font-bold text-white">
                          Resultado guardado ({zenResult.analyzedAt})
                        </span>
                        <span className="px-2.5 py-0.5 rounded-lg bg-cyan-500/15 text-cyan-200 border border-cyan-500/30 font-semibold">
                          Ratio: {zenResult.ratioMode}
                        </span>
                      </div>

                      <div className="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-6 gap-2 text-xs">
                        {[
                          ["MCLK / UCLK", `${zenResult.mclkMhz ?? "?"} / ${zenResult.uclkMhz ?? "?"}`],
                          ["FCLK", zenResult.fclkMhz ? `${zenResult.fclkMhz} MHz` : "N/D"],
                          [
                            "Primarios",
                            zenResult.tcl
                              ? `${zenResult.tcl}-${zenResult.trcd ?? "?"}-${zenResult.trp ?? "?"}-${zenResult.tras ?? "?"}`
                              : "N/D",
                          ],
                          ["tRFC / tREFI", `${zenResult.trfc ?? "?"} / ${zenResult.trefi ?? "?"}`],
                          ["VSOC / VDD", `${zenResult.vsocV ?? "?"}V / ${zenResult.vddV ?? "?"}V`],
                          [
                            "MCR / PD / GDM",
                            `${zenResult.mcr ?? "?"} / ${zenResult.powerDown ?? "?"} / ${zenResult.gdm ?? "?"}`,
                          ],
                        ].map(([k, v]) => (
                          <div
                            key={k}
                            className="rounded-xl bg-white/[0.03] border border-white/6 p-2.5"
                          >
                            <span className="text-[10px] text-zinc-500 block">{k}</span>
                            <span className="font-mono font-semibold text-white">{v}</span>
                          </div>
                        ))}
                      </div>

                      <div className="space-y-2">
                        {zenResult.findings.map((f, i) => (
                          <div
                            key={`${f.title}-${i}`}
                            className={`rounded-xl border p-3 text-xs space-y-1 ${severityBadge(
                              f.severity
                            )}`}
                          >
                            <p className="font-bold">{f.title}</p>
                            <p className="opacity-90">{f.detail}</p>
                          </div>
                        ))}
                      </div>
                    </div>
                  )}
                </section>

                {/* BIOS Checklist */}
                <section className="glass-panel rounded-2xl p-5 space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <h4 className="text-sm font-bold text-white flex items-center gap-2">
                      <ShieldAlert className="w-4 h-4 text-cyan-400" />
                      Checklist BIOS Personalizado ({report.biosRam.motherboardVendor}{" "}
                      {report.biosRam.motherboardModel})
                    </h4>
                    <span className="text-[11px] font-mono text-zinc-400">
                      BIOS {report.biosRam.biosVersion} ({report.biosRam.biosDate || "N/D"})
                    </span>
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                    {report.biosRam.biosChecklist.map((item) => (
                      <div
                        key={item.title}
                        className="rounded-xl bg-white/[0.03] border border-white/8 p-3.5 text-xs space-y-1.5"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-bold text-white">{item.title}</span>
                          <span className="px-2 py-0.5 rounded-md bg-cyan-500/15 text-cyan-200 text-[10px] font-semibold">
                            {item.statusHint}
                          </span>
                        </div>
                        <p className="text-cyan-300 font-mono text-[11px]">
                          Objetivo: {item.targetSetting}
                        </p>
                        <p className="text-zinc-400 text-[11px]">{item.whyItMatters}</p>
                      </div>
                    ))}
                  </div>
                </section>
              </div>
            )}
          </>
        )
      )}
    </div>
  );
}

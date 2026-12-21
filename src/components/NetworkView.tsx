import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Globe,
  Info,
  Loader2,
  Lock,
  Play,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  Square,
  Wifi,
  Zap,
} from "lucide-react";
import {
  applyDnsProvider,
  flushDnsCache,
  getNetworkAudit,
  pingSingleSample,
  runDnsBenchmark,
  runPingJitterTest,
  setEthernetEeeTweak,
  setNetworkThrottlingTweak,
} from "../lib/tauri";
import type {
  ChassisType,
  DnsBenchmarkResult,
  LivePingSample,
  NetworkAuditState,
  PingTestReport,
} from "../types/system";
import { InteractiveChart } from "./InteractiveChart";

interface NetworkViewProps {
  chassis: ChassisType;
  isAdmin: boolean;
}

const formatPingMs = (ms: number) => (ms < 0.5 ? "< 1 ms" : `${ms.toFixed(1)} ms`);
const formatPingInt = (ms: number) => (ms < 0.5 ? "<1" : ms.toFixed(0));

export function NetworkView({ chassis, isAdmin }: NetworkViewProps) {
  const [audit, setAudit] = useState<NetworkAuditState | null>(null);
  const [loading, setLoading] = useState(true);
  const [pingReport, setPingReport] = useState<PingTestReport | null>(null);
  const [customHost, setCustomHost] = useState("");
  const [pinging, setPinging] = useState(false);

  // 30s Live Stability Monitor
  const [monitorTargetMode, setMonitorTargetMode] = useState<"router" | "cloudflare" | "aws" | "custom">("cloudflare");
  const [monitoring, setMonitoring] = useState(false);
  const [liveSamples, setLiveSamples] = useState<LivePingSample[]>([]);
  const monitorTimerRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const monitorCountRef = useRef(0);
  const monitorSessionRef = useRef(0);
  const monitorInFlightRef = useRef(false);

  // DNS benchmark
  const [dnsResults, setDnsResults] = useState<DnsBenchmarkResult[] | null>(null);
  const [benchingDns, setBenchingDns] = useState(false);
  const [busyAction, setBusyAction] = useState(false);
  const [feedback, setFeedback] = useState<{ ok: boolean; msg: string } | null>(null);

  const loadAudit = useCallback(async () => {
    setLoading(true);
    try {
      const res = await getNetworkAudit();
      setAudit(res);
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadAudit();
  }, [loadAudit]);

  const stopMonitor = useCallback(() => {
    monitorSessionRef.current += 1;
    monitorInFlightRef.current = false;
    if (monitorTimerRef.current) {
      clearInterval(monitorTimerRef.current);
      monitorTimerRef.current = null;
    }
    setMonitoring(false);
  }, []);

  useEffect(() => {
    return () => {
      monitorSessionRef.current += 1;
      monitorInFlightRef.current = false;
      if (monitorTimerRef.current) {
        clearInterval(monitorTimerRef.current);
      }
    };
  }, []);

  const resolveMonitorHost = (): string => {
    if (monitorTargetMode === "router" && audit?.defaultGatewayIp) {
      return audit.defaultGatewayIp;
    }
    if (monitorTargetMode === "aws") {
      return "dynamodb.sa-east-1.amazonaws.com";
    }
    if (monitorTargetMode === "custom" && customHost.trim().length > 0) {
      return customHost.trim();
    }
    return "1.1.1.1";
  };

  const handleToggleMonitor = async () => {
    if (monitoring) {
      stopMonitor();
      return;
    }
    const targetHost = resolveMonitorHost();
    const sessionId = monitorSessionRef.current + 1;
    monitorSessionRef.current = sessionId;
    monitorInFlightRef.current = false;
    setFeedback(null);
    setLiveSamples([]);
    monitorCountRef.current = 0;
    setMonitoring(true);

    const runTick = async () => {
      if (monitorSessionRef.current !== sessionId || monitorInFlightRef.current) {
        return;
      }
      if (monitorCountRef.current >= 30) {
        stopMonitor();
        return;
      }
      monitorInFlightRef.current = true;
      monitorCountRef.current += 1;
      try {
        const sample = await pingSingleSample(targetHost);
        if (monitorSessionRef.current !== sessionId) return;
        setLiveSamples((prev) => [...prev, sample]);
      } catch (err) {
        if (monitorSessionRef.current !== sessionId) return;
        setFeedback({ ok: false, msg: String(err) });
        stopMonitor();
        return;
      } finally {
        if (monitorSessionRef.current === sessionId) {
          monitorInFlightRef.current = false;
        }
      }
      if (monitorSessionRef.current === sessionId && monitorCountRef.current >= 30) {
        stopMonitor();
      }
    };

    void runTick();
    monitorTimerRef.current = setInterval(() => {
      void runTick();
    }, 1000);
  };

  const handleRunPing = async () => {
    setPinging(true);
    setFeedback(null);
    try {
      const res = await runPingJitterTest(customHost);
      setPingReport(res);
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setPinging(false);
    }
  };

  const handleRunDnsBench = async () => {
    setBenchingDns(true);
    setFeedback(null);
    try {
      const res = await runDnsBenchmark();
      setDnsResults(res);
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setBenchingDns(false);
    }
  };

  const handleApplyDns = async (providerName: string, servers: string[]) => {
    if (!audit?.primaryAdapter || busyAction) return;
    setBusyAction(true);
    setFeedback(null);
    try {
      const msg = await applyDnsProvider(
        audit.primaryAdapter.interfaceIndex,
        audit.primaryAdapter.name,
        providerName,
        servers
      );
      setFeedback({ ok: true, msg });
      await loadAudit();
      if (dnsResults) {
        const updated = await runDnsBenchmark();
        setDnsResults(updated);
      }
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setBusyAction(false);
    }
  };

  const handleToggleThrottling = async () => {
    if (!audit || busyAction) return;
    setBusyAction(true);
    setFeedback(null);
    try {
      const msg = await setNetworkThrottlingTweak(!audit.throttlingDisabled);
      setFeedback({ ok: true, msg });
      await loadAudit();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setBusyAction(false);
    }
  };

  const handleToggleEee = async () => {
    if (
      !audit?.primaryAdapter ||
      !audit.eeeRegistryKeyword ||
      audit.eeeEnabled === null ||
      busyAction
    ) {
      return;
    }
    setBusyAction(true);
    setFeedback(null);
    try {
      const msg = await setEthernetEeeTweak(
        audit.primaryAdapter.name,
        audit.eeeRegistryKeyword,
        audit.eeeEnabled // disable EEE if currently enabled
      );
      setFeedback({ ok: true, msg });
      await loadAudit();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setBusyAction(false);
    }
  };

  const handleFlushDns = async () => {
    setBusyAction(true);
    setFeedback(null);
    try {
      const msg = await flushDnsCache();
      setFeedback({ ok: true, msg });
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setBusyAction(false);
    }
  };

  const liveStats = useMemo(() => {
    if (liveSamples.length === 0) return null;
    const valid = liveSamples
      .map((s) => s.rttMs)
      .filter((v): v is number => v !== null);
    const loss = Number(
      (((liveSamples.length - valid.length) / liveSamples.length) * 100).toFixed(1)
    );
    if (valid.length === 0) {
      return { avg: 0, min: 0, max: 0, jitter: 0, loss };
    }
    const min = Math.min(...valid);
    const max = Math.max(...valid);
    const avg = Number((valid.reduce((a, b) => a + b, 0) / valid.length).toFixed(1));
    let jitter = 0;
    if (valid.length >= 2) {
      let sumDiff = 0;
      for (let i = 1; i < valid.length; i++) {
        sumDiff += Math.abs(valid[i] - valid[i - 1]);
      }
      jitter = Number((sumDiff / (valid.length - 1)).toFixed(1));
    }
    return { avg, min, max, jitter, loss };
  }, [liveSamples]);

  const primary = audit?.primaryAdapter;
  const eeeUnavailable = !audit?.eeeRegistryKeyword || audit.eeeEnabled === null;
  const eeeDisabled = audit?.eeeEnabled === false;

  return (
    <div className="space-y-6">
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

      {/* Physical Link & VPN Guard Strip */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-start gap-3">
            <div className="p-2.5 rounded-xl bg-sky-500/15 border border-sky-500/25">
              <Wifi className="w-5 h-5 text-sky-400" />
            </div>
            <div>
              <h3 className="text-base font-bold text-white">
                Auditoría Física de Red & Guardia VPN
              </h3>
              <p className="text-xs text-zinc-400 mt-0.5">
                {loading
                  ? "Analizando adaptadores..."
                  : primary
                  ? `${primary.name} (${primary.description}) · ${primary.mediaType} @ ${primary.linkSpeedMbps} Mbps`
                  : "No se detectó un adaptador físico activo."}
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              disabled={busyAction}
              onClick={() => void handleFlushDns()}
              className="px-3 py-1.5 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 cursor-pointer"
            >
              Flush DNS
            </button>
            <button
              disabled={loading}
              onClick={() => void loadAudit()}
              className="px-3 py-1.5 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
              Actualizar
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3 text-xs">
          <div
            className={`rounded-xl p-3 border ${
              audit?.ethernet100mbpsTrap
                ? "bg-rose-500/10 border-rose-500/30 text-rose-200"
                : "bg-white/[0.03] border-white/8 text-zinc-200"
            }`}
          >
            <span className="text-zinc-400 block mb-1">Velocidad de Enlace</span>
            <strong className="text-sm">
              {primary ? `${primary.linkSpeedMbps} Mbps` : "N/D"}
            </strong>
            {audit?.ethernet100mbpsTrap && (
              <p className="text-[11px] text-rose-300 mt-1">
                Trampa de 100 Mbps detectada: revisá tu cable Ethernet (Cat5e/Cat6) o puerto del router.
              </p>
            )}
          </div>

          <div
            className={`rounded-xl p-3 border ${
              audit?.wifi24ghzTrap
                ? "bg-amber-500/10 border-amber-500/30 text-amber-200"
                : "bg-white/[0.03] border-white/8 text-zinc-200"
            }`}
          >
            <span className="text-zinc-400 block mb-1">Medio / Banda Wi-Fi</span>
            <strong className="text-sm">
              {primary
                ? primary.wifiBand
                  ? `Wi-Fi ${primary.wifiBand}`
                  : primary.mediaType
                : "N/D"}
            </strong>
            {audit?.wifi24ghzTrap && (
              <p className="text-[11px] text-amber-300 mt-1">
                Conectado a 2.4 GHz (alta interferencia). Pasate a 5 GHz o cable para menos jitter.
              </p>
            )}
          </div>

          <div className="rounded-xl p-3 border bg-white/[0.03] border-white/8 text-zinc-200">
            <span className="text-zinc-400 block mb-1">Gateway (Tu Router)</span>
            <strong className="text-sm font-mono">
              {audit?.defaultGatewayIp ?? "N/D"}
            </strong>
          </div>

          <div className="rounded-xl p-3 border bg-white/[0.03] border-white/8 text-zinc-200">
            <span className="text-zinc-400 block mb-1">DNS Activos ({primary?.name ?? "Red"})</span>
            <strong className="text-sm font-mono break-all">
              {primary && primary.currentDns.length > 0
                ? primary.currentDns.join(", ")
                : "Automático (DHCP)"}
            </strong>
          </div>
        </div>

        {audit && audit.activeVpnNames.length > 0 && (
          <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 p-3 flex items-start gap-2.5 text-xs text-amber-100">
            <ShieldAlert className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
            <div>
              <strong className="text-amber-300">Guardia VPN Activa:</strong> Se detectaron túneles virtuales ({audit.activeVpnNames.join(" · ")}). Los cambios de DNS solo se aplican al adaptador físico para no romper tu VPN.
            </div>
          </div>
        )}
      </section>

      {/* Ping & Jitter Doctor (Router vs ISP + Custom Host) */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-base font-bold text-white flex items-center gap-2">
              <Activity className="w-4 h-4 text-cyan-400" />
              Ping & Jitter Doctor (Router vs. ISP + Sudamérica)
            </h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Compara tu Gateway local contra nodos externos y un servidor personalizado para aislar si el lag es de tu casa o de tu proveedor.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={customHost}
              onChange={(e) => setCustomHost(e.target.value)}
              placeholder="IP o dominio opcional (ej. riot.com)"
              className="px-3 py-2 rounded-xl bg-black/30 border border-white/10 text-xs text-white placeholder:text-zinc-500 focus:outline-none focus:border-cyan-500/40 w-56"
            />
            <button
              disabled={pinging}
              onClick={() => void handleRunPing()}
              className="px-4 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-50 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
            >
              {pinging ? <Loader2 className="w-4 h-4 animate-spin" /> : <Activity className="w-4 h-4" />}
              {pinging ? "Midiendo (6 muestras)..." : "Medir Ping & Jitter"}
            </button>
          </div>
        </div>

        {pingReport && (
          <div className="space-y-4">
            <div
              className={`rounded-xl border p-3.5 text-xs space-y-1 ${
                pingReport.diagnosis.severity === "optimal"
                  ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-100"
                  : pingReport.diagnosis.severity === "warning"
                  ? "bg-amber-500/10 border-amber-500/30 text-amber-100"
                  : "bg-rose-500/10 border-rose-500/30 text-rose-100"
              }`}
            >
              <strong className="text-sm text-white block">
                Diagnóstico Router vs. ISP: {pingReport.diagnosis.verdict}
              </strong>
              <p>{pingReport.diagnosis.summary}</p>
              <p className="text-[11px] opacity-90">{pingReport.diagnosis.recommendation}</p>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-5 gap-3">
              {pingReport.nodes.map((node) => {
                const jitterColor = !node.reachable
                  ? "text-rose-400"
                  : node.jitterMs < 5
                  ? "text-emerald-300"
                  : node.jitterMs < 15
                  ? "text-amber-300"
                  : "text-rose-400";

                return (
                  <div
                    key={`${node.label}-${node.host}`}
                    className="rounded-xl bg-white/[0.03] border border-white/8 p-4 space-y-2 text-xs"
                  >
                    <div>
                      <span className="font-bold text-white block truncate">{node.label}</span>
                      <span className="text-[11px] text-zinc-500 block truncate">
                        {node.region} · {node.host}
                      </span>
                    </div>
                    {node.reachable ? (
                      <>
                        <div className="flex items-baseline justify-between pt-1">
                          <span className="text-2xl font-bold text-cyan-300 tabular-nums">
                            {formatPingMs(node.avgMs)}
                          </span>
                          <span className={`font-semibold tabular-nums ${jitterColor}`}>
                            Jitter {node.jitterMs.toFixed(1)} ms
                          </span>
                        </div>
                        <div className="flex justify-between text-[11px] text-zinc-400 pt-1 border-t border-white/5">
                          <span>Min/Max: {formatPingInt(node.minMs)}/{formatPingInt(node.maxMs)} ms</span>
                          <span>Loss: {node.packetLossPercent}%</span>
                        </div>
                      </>
                    ) : (
                      <p className="text-rose-400 font-semibold py-2">
                        Sin respuesta ICMP (100% pérdida)
                      </p>
                    )}
                  </div>
                );
              })}
            </div>
          </div>
        )}
      </section>

      {/* Live 30s Stability Monitor */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-base font-bold text-white flex items-center gap-2">
              <Activity className="w-4 h-4 text-emerald-400" />
              Monitor de Estabilidad en Vivo (30s)
            </h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Envía 1 ping por segundo durante 30 segundos para cazar micro-cortes o picos de packet loss que un test corto no ve.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {(
              [
                ["router", "Router", !audit?.defaultGatewayIp],
                ["cloudflare", "Cloudflare 1.1.1.1", false],
                ["aws", "AWS São Paulo", false],
                ["custom", "Personalizado", customHost.trim().length === 0],
              ] as const
            ).map(([mode, label, disabledOpt]) => (
              <button
                key={mode}
                disabled={monitoring || disabledOpt}
                onClick={() => setMonitorTargetMode(mode)}
                className={`px-3 py-1.5 rounded-lg text-[11px] font-semibold border transition-colors cursor-pointer disabled:opacity-40 ${
                  monitorTargetMode === mode
                    ? "bg-cyan-500/20 text-cyan-200 border-cyan-500/40"
                    : "bg-white/5 text-zinc-400 border-white/8 hover:text-zinc-200"
                }`}
              >
                {label}
              </button>
            ))}

            <button
              onClick={() => void handleToggleMonitor()}
              className={`px-4 py-1.5 rounded-xl text-xs font-bold flex items-center gap-1.5 cursor-pointer ${
                monitoring
                  ? "bg-rose-500 hover:bg-rose-400 text-white"
                  : "bg-emerald-500 hover:bg-emerald-400 text-slate-950"
              }`}
            >
              {monitoring ? <Square className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
              {monitoring ? `Detener (${liveSamples.length}/30)` : "Iniciar Monitor 30s"}
            </button>
          </div>
        </div>

        {liveSamples.length > 0 && (
          <div className="space-y-3">
            {liveStats && (
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 text-xs">
                <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3">
                  <span className="text-zinc-400 block">Promedio</span>
                  <strong className="text-base text-cyan-300 tabular-nums">
                    {liveStats.loss < 100 ? formatPingMs(liveStats.avg) : "N/D"}
                  </strong>
                </div>
                <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3">
                  <span className="text-zinc-400 block">Min / Max</span>
                  <strong className="text-base text-white tabular-nums">
                    {liveStats.loss < 100
                      ? `${formatPingInt(liveStats.min)} / ${formatPingInt(liveStats.max)} ms`
                      : "N/D"}
                  </strong>
                </div>
                <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3">
                  <span className="text-zinc-400 block">Jitter en vivo</span>
                  <strong className="text-base text-amber-300 tabular-nums">{liveStats.jitter} ms</strong>
                </div>
                <div className="rounded-xl bg-white/[0.03] border border-white/8 p-3">
                  <span className="text-zinc-400 block">Packet Loss</span>
                  <strong
                    className={`text-base tabular-nums ${
                      liveStats.loss > 0 ? "text-rose-400" : "text-emerald-300"
                    }`}
                  >
                    {liveStats.loss}%
                  </strong>
                </div>
              </div>
            )}

            <div className="rounded-xl bg-[#070a0f] border border-white/8 p-3.5 space-y-2">
              <InteractiveChart
                series={[
                  {
                    label: `RTT (${liveSamples[0]?.host ?? "Host"})`,
                    color: "#22d3ee",
                    values: liveSamples.map((s) => s.rttMs),
                    unit: " ms",
                  },
                ]}
                height={128}
                minY={0}
                unit=" ms"
                xLabels={liveSamples.map((s, idx) => `#${idx + 1} · ${s.timestamp}`)}
                highlightNullPoints
                emptyText="Recolectando primera pareja de pings en vivo..."
              />
              <p className="text-[11px] text-zinc-500">
                Pasá el mouse sobre la curva para ver el ping exacto de cada segundo · Puntos rojos = paquete perdido.
              </p>
            </div>
          </div>
        )}
      </section>

      {/* DNS Benchmark & Switcher */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-base font-bold text-white flex items-center gap-2">
              <Globe className="w-4 h-4 text-emerald-400" />
              Benchmark Real de DNS (Públicos + Tu ISP Actual)
            </h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Compara velocidad real de resolución y seguridad contra Cloudflare Security, AdGuard, Quad9, OpenDNS, Control D y tu DNS actual.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {primary && (
              <button
                disabled={!isAdmin || busyAction}
                onClick={() => void handleApplyDns("DHCP Automático", [])}
                title={isAdmin ? "Restaurar DNS automático" : "Requiere modo Administrador"}
                className="px-3 py-2 rounded-xl bg-white/5 hover:bg-white/10 disabled:opacity-40 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
              >
                {!isAdmin ? <Lock className="w-3.5 h-3.5" /> : <RotateCcw className="w-3.5 h-3.5" />}
                Restaurar DHCP
              </button>
            )}
            <button
              disabled={benchingDns}
              onClick={() => void handleRunDnsBench()}
              className="px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
            >
              {benchingDns ? <Loader2 className="w-4 h-4 animate-spin" /> : <Globe className="w-4 h-4" />}
              {benchingDns ? "Probando 7+ DNS..." : "Probar DNS más rápido"}
            </button>
          </div>
        </div>

        {dnsResults && (
          <div className="space-y-2">
            {dnsResults.map((d, idx) => (
              <div
                key={`${d.providerName}-${d.primaryIp}`}
                className="rounded-xl bg-white/[0.02] border border-white/8 p-3.5 flex flex-wrap items-center justify-between gap-3 text-xs"
              >
                <div className="flex items-center gap-3">
                  <span className="w-6 h-6 rounded-lg bg-white/5 flex items-center justify-center font-bold text-cyan-300">
                    #{idx + 1}
                  </span>
                  <div>
                    <span className="font-bold text-white flex flex-wrap items-center gap-2">
                      {d.providerName}
                      <span className="text-[10px] px-2 py-0.5 rounded bg-white/5 text-zinc-300 border border-white/10">
                        {d.useCase}
                      </span>
                      {d.isCurrent && (
                        <span className="text-[10px] px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-500/25">
                          En uso
                        </span>
                      )}
                    </span>
                    <span className="text-[11px] text-zinc-400 font-mono">
                      {d.primaryIp} · {d.secondaryIp}
                    </span>
                  </div>
                </div>

                <div className="flex items-center gap-3">
                  <span className="font-mono font-bold text-cyan-300">
                    {d.avgQueryMs !== null ? `${d.avgQueryMs.toFixed(1)} ms` : "Timeout"}
                  </span>
                  <button
                    disabled={!isAdmin || !primary || busyAction || d.isCurrent || !d.reachable}
                    onClick={() =>
                      void handleApplyDns(d.providerName, [d.primaryIp, d.secondaryIp])
                    }
                    title={isAdmin ? "Aplicar este DNS" : "Requiere modo Administrador"}
                    className="px-3 py-1.5 rounded-lg bg-cyan-500/20 hover:bg-cyan-500/30 disabled:opacity-40 text-cyan-200 font-semibold border border-cyan-500/30 cursor-pointer"
                  >
                    {!isAdmin ? "Requiere Admin" : d.isCurrent ? "Activo" : "Aplicar DNS"}
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* NetworkThrottlingIndex Tweak + Ethernet EEE Tweak + Anti-TCP Snake Oil Box */}
      <section className="glass-panel rounded-2xl p-5 space-y-5">
        {!isAdmin && (
          <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 px-3.5 py-2.5 text-xs text-amber-200 flex items-center gap-2">
            <Lock className="w-3.5 h-3.5 text-amber-400 shrink-0" />
            <span>Requiere modo Administrador para aplicar cambios de adaptador/registro HKLM (DNS, NetworkThrottlingIndex y EEE).</span>
          </div>
        )}

        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="space-y-1 max-w-2xl">
            <h3 className="text-sm font-bold text-white flex items-center gap-2">
              <Zap className="w-4 h-4 text-cyan-400" />
              Desactivar Estrangulamiento de Red Multimedia (NetworkThrottlingIndex)
            </h3>
            <p className="text-xs text-zinc-300">
              Por defecto Windows limita los paquetes no-multimedia a 10 por ms cuando reproducís audio/video o compartís pantalla en Discord. Desactivarlo evita cuellos de botella manteniendo <code className="text-cyan-300">SystemResponsiveness = 10</code> (seguro para el audio de Discord).
            </p>
          </div>

          <button
            disabled={!isAdmin || busyAction || !audit}
            onClick={() => void handleToggleThrottling()}
            title={isAdmin ? "Alternar NetworkThrottlingIndex" : "Requiere modo Administrador"}
            className={`relative w-12 h-6 rounded-full transition-colors cursor-pointer shrink-0 flex items-center px-1 disabled:opacity-35 disabled:cursor-not-allowed ${
              audit?.throttlingDisabled ? "bg-emerald-500" : "bg-zinc-700"
            }`}
          >
            <span
              className={`w-4 h-4 rounded-full bg-white shadow transition-transform ${
                audit?.throttlingDisabled ? "translate-x-6" : "translate-x-0"
              }`}
            />
          </button>
        </div>

        <div className="border-t border-white/8 pt-4 flex flex-wrap items-center justify-between gap-4">
          <div className="space-y-1 max-w-2xl">
            <div className="flex flex-wrap items-center gap-2">
              <h3 className="text-sm font-bold text-white flex items-center gap-2">
                <Zap className="w-4 h-4 text-emerald-400" />
                Desactivar Ahorro Energy-Efficient Ethernet (EEE / Green Ethernet)
              </h3>
              {chassis === "laptop" && (
                <span className="text-[10px] px-2 py-0.5 rounded bg-rose-500/15 text-rose-300 border border-rose-500/25 flex items-center gap-1 font-semibold">
                  <Lock className="w-3 h-3" />
                  Bloqueado en Notebook
                </span>
              )}
            </div>
            <p className="text-xs text-zinc-300">
              Evita que el puerto Ethernet entre en micro-reposo entre paquetes (causal clásico de micro-lag en adaptadores Realtek/Intel en Desktop). Totalmente reversible en Centro de Seguridad.
            </p>
            {audit?.eeeDisplayName && (
              <p className="text-[11px] text-zinc-400">
                Propiedad detectada: <code className="text-cyan-300">{audit.eeeDisplayName}</code> ({audit.eeeRegistryKeyword})
              </p>
            )}
          </div>

          <button
            disabled={!isAdmin || busyAction || !audit || eeeUnavailable || chassis === "laptop"}
            onClick={() => void handleToggleEee()}
            title={
              !isAdmin
                ? "Requiere modo Administrador"
                : chassis === "laptop"
                ? "Bloqueado en Notebook para cuidar batería"
                : eeeUnavailable
                ? "Propiedad EEE no expuesta por este adaptador"
                : "Alternar ahorro EEE"
            }
            className={`relative w-12 h-6 rounded-full transition-colors cursor-pointer shrink-0 flex items-center px-1 disabled:opacity-35 disabled:cursor-not-allowed ${
              eeeDisabled ? "bg-emerald-500" : "bg-zinc-700"
            }`}
          >
            <span
              className={`w-4 h-4 rounded-full bg-white shadow transition-transform ${
                eeeDisabled ? "translate-x-6" : "translate-x-0"
              }`}
            />
          </button>
        </div>

        <div className="rounded-xl border border-sky-500/20 bg-sky-500/[0.05] p-3.5 flex items-start gap-2.5 text-xs text-sky-100/90">
          <Info className="w-4 h-4 text-sky-400 shrink-0 mt-0.5" />
          <div>
            <strong className="text-white">Por qué NO tocamos TCP Auto-Tuning:</strong> Los juegos online y llamadas de Discord usan <strong>UDP</strong>, no TCP. Desactivar el Auto-Tuning de TCP (como hacen scripts antiguos) no baja el ping y arruina tu velocidad de descarga en Steam y navegadores.
          </div>
        </div>
      </section>
    </div>
  );
}

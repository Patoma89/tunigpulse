import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Globe,
  Info,
  Loader2,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  Wifi,
  Zap,
} from "lucide-react";
import {
  applyDnsProvider,
  flushDnsCache,
  getNetworkAudit,
  runDnsBenchmark,
  runPingJitterTest,
  setNetworkThrottlingTweak,
} from "../lib/tauri";
import type {
  DnsBenchmarkResult,
  NetworkAuditState,
  PingNodeResult,
} from "../types/system";

export function NetworkView() {
  const [audit, setAudit] = useState<NetworkAuditState | null>(null);
  const [loading, setLoading] = useState(true);
  const [pingResults, setPingResults] = useState<PingNodeResult[] | null>(null);
  const [pinging, setPinging] = useState(false);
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

  const handleRunPing = async () => {
    setPinging(true);
    setFeedback(null);
    try {
      const res = await runPingJitterTest();
      setPingResults(res);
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

  const primary = audit?.primaryAdapter;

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

        <div className="grid grid-cols-1 md:grid-cols-3 gap-3 text-xs">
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
            <span className="text-zinc-400 block mb-1">DNS Activos ({primary?.name ?? "Red"})</span>
            <strong className="text-sm font-mono">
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

      {/* Ping & Jitter Doctor */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-base font-bold text-white flex items-center gap-2">
              <Activity className="w-4 h-4 text-cyan-400" />
              Ping & Jitter Doctor (Nodos Sudamérica / Gaming)
            </h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Mide latencia real, variación entre paquetes (jitter) y pérdida de paquetes contra nodos locales y São Paulo.
            </p>
          </div>
          <button
            disabled={pinging}
            onClick={() => void handleRunPing()}
            className="px-4 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-50 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
          >
            {pinging ? <Loader2 className="w-4 h-4 animate-spin" /> : <Activity className="w-4 h-4" />}
            {pinging ? "Midiendo (6 muestras)..." : "Medir Ping & Jitter"}
          </button>
        </div>

        {pingResults && (
          <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-3">
            {pingResults.map((node) => {
              const jitterColor = !node.reachable
                ? "text-rose-400"
                : node.jitterMs < 5
                ? "text-emerald-300"
                : node.jitterMs < 15
                ? "text-amber-300"
                : "text-rose-400";

              return (
                <div
                  key={node.host}
                  className="rounded-xl bg-white/[0.03] border border-white/8 p-4 space-y-2 text-xs"
                >
                  <div>
                    <span className="font-bold text-white block">{node.label}</span>
                    <span className="text-[11px] text-zinc-500">{node.region}</span>
                  </div>
                  {node.reachable ? (
                    <>
                      <div className="flex items-baseline justify-between pt-1">
                        <span className="text-2xl font-bold text-cyan-300 tabular-nums">
                          {node.avgMs.toFixed(1)} ms
                        </span>
                        <span className={`font-semibold tabular-nums ${jitterColor}`}>
                          Jitter {node.jitterMs.toFixed(1)} ms
                        </span>
                      </div>
                      <div className="flex justify-between text-[11px] text-zinc-400 pt-1 border-t border-white/5">
                        <span>Min/Max: {node.minMs.toFixed(0)}/{node.maxMs.toFixed(0)} ms</span>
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
        )}
      </section>

      {/* DNS Benchmark & Switcher */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-base font-bold text-white flex items-center gap-2">
              <Globe className="w-4 h-4 text-emerald-400" />
              Benchmark Real de DNS & Cambio en 1 Clic
            </h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Mide el tiempo real de resolución de dominios desde tu conexión (no solo ping a la IP).
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {primary && (
              <button
                disabled={busyAction}
                onClick={() => void handleApplyDns("DHCP Automático", [])}
                className="px-3 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
              >
                <RotateCcw className="w-3.5 h-3.5" />
                Restaurar DHCP
              </button>
            )}
            <button
              disabled={benchingDns}
              onClick={() => void handleRunDnsBench()}
              className="px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
            >
              {benchingDns ? <Loader2 className="w-4 h-4 animate-spin" /> : <Globe className="w-4 h-4" />}
              {benchingDns ? "Probando DNS..." : "Probar DNS más rápido"}
            </button>
          </div>
        </div>

        {dnsResults && (
          <div className="space-y-2">
            {dnsResults.map((d, idx) => (
              <div
                key={d.primaryIp}
                className="rounded-xl bg-white/[0.02] border border-white/8 p-3.5 flex flex-wrap items-center justify-between gap-3 text-xs"
              >
                <div className="flex items-center gap-3">
                  <span className="w-6 h-6 rounded-lg bg-white/5 flex items-center justify-center font-bold text-cyan-300">
                    #{idx + 1}
                  </span>
                  <div>
                    <span className="font-bold text-white flex items-center gap-2">
                      {d.providerName}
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
                    disabled={!primary || busyAction || d.isCurrent || !d.reachable}
                    onClick={() =>
                      void handleApplyDns(d.providerName, [d.primaryIp, d.secondaryIp])
                    }
                    className="px-3 py-1.5 rounded-lg bg-cyan-500/20 hover:bg-cyan-500/30 disabled:opacity-40 text-cyan-200 font-semibold border border-cyan-500/30 cursor-pointer"
                  >
                    {d.isCurrent ? "Activo" : "Aplicar DNS"}
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      {/* NetworkThrottlingIndex Tweak + Anti-TCP Snake Oil Box */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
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
            disabled={busyAction || !audit}
            onClick={() => void handleToggleThrottling()}
            className={`relative w-12 h-6 rounded-full transition-colors cursor-pointer shrink-0 flex items-center px-1 ${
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

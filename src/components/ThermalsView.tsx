import { useCallback, useEffect, useRef, useState } from "react";
import {
  AlertOctagon,
  AlertTriangle,
  Bell,
  BellOff,
  CheckCircle2,
  Cpu,
  Flame,
  Gauge,
  Info,
  Loader2,
  Minimize2,
  RefreshCw,
  ShieldAlert,
  Thermometer,
} from "lucide-react";
import { getAppSettings, getThermalSnapshot, saveAppSettings } from "../lib/tauri";
import type { AppSettings, ThermalSensor, ThermalSnapshot } from "../types/system";
import { InteractiveChart } from "./InteractiveChart";

interface ThermalThresholds {
  cpuWarn: number;
  cpuCrit: number;
  gpuWarn: number;
  gpuCrit: number;
  ssdWarn: number;
  ssdCrit: number;
  soundEnabled: boolean;
}

const THRESHOLDS_KEY = "tunigpulse_thermal_thresholds";

const DEFAULT_THRESHOLDS: ThermalThresholds = {
  cpuWarn: 80,
  cpuCrit: 92,
  gpuWarn: 78,
  gpuCrit: 88,
  ssdWarn: 58,
  ssdCrit: 70,
  soundEnabled: false,
};

let cachedThresholds: ThermalThresholds | null = null;

function loadThresholds(): ThermalThresholds {
  if (cachedThresholds) return cachedThresholds;
  try {
    const raw = localStorage.getItem(THRESHOLDS_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as
        | { v?: number; data?: Partial<ThermalThresholds> }
        | Partial<ThermalThresholds>;
      const data =
        "v" in parsed && parsed.v === 1 && parsed.data ? parsed.data : parsed;
      cachedThresholds = { ...DEFAULT_THRESHOLDS, ...data };
      return cachedThresholds;
    }
  } catch {}
  cachedThresholds = DEFAULT_THRESHOLDS;
  return cachedThresholds;
}

function persistThresholds(next: ThermalThresholds) {
  cachedThresholds = next;
  try {
    localStorage.setItem(
      THRESHOLDS_KEY,
      JSON.stringify({ v: 1, data: next })
    );
  } catch {}
}

function playAlertChime() {
  try {
    const ctx = new AudioContext();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = "sine";
    osc.frequency.value = 660;
    gain.gain.setValueAtTime(0.08, ctx.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.35);
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.35);
    setTimeout(() => {
      void ctx.close().catch(() => {});
    }, 500);
  } catch {}
}

function getSensorLimits(
  sensor: ThermalSensor,
  t: ThermalThresholds
): { warn: number; crit: number } {
  if (sensor.category === "GPU") return { warn: t.gpuWarn, crit: t.gpuCrit };
  if (sensor.category === "Almacenamiento") return { warn: t.ssdWarn, crit: t.ssdCrit };
  return { warn: t.cpuWarn, crit: t.cpuCrit };
}

export function ThermalsView() {
  const [snap, setSnap] = useState<ThermalSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [thresholds, setThresholds] = useState<ThermalThresholds>(() => loadThresholds());
  const thresholdsRef = useRef<ThermalThresholds>(thresholds);
  const [appSettings, setAppSettings] = useState<AppSettings | null>(null);
  const [minMax, setMinMax] = useState<Record<string, { min: number; max: number }>>({});
  const [history, setHistory] = useState<Record<string, number[]>>({});
  const [timeLabels, setTimeLabels] = useState<string[]>([]);
  const lastAlertPlayedRef = useRef<number>(0);
  const inFlightRef = useRef<boolean>(false);
  const mountedRef = useRef<boolean>(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    thresholdsRef.current = thresholds;
  }, [thresholds]);

  useEffect(() => {
    void getAppSettings()
      .then((cfg) => {
        setAppSettings(cfg);
        setThresholds((prev) => {
          const synced: ThermalThresholds = {
            ...prev,
            cpuWarn: cfg.cpuWarnC,
            cpuCrit: cfg.cpuCritC,
            gpuWarn: cfg.gpuWarnC,
            gpuCrit: cfg.gpuCritC,
            ssdWarn: cfg.ssdWarnC,
            ssdCrit: cfg.ssdCritC,
          };
          thresholdsRef.current = synced;
          return synced;
        });
      })
      .catch(() => {});
  }, []);

  const syncSettingsPatch = (patch: Partial<AppSettings>) => {
    setAppSettings((prev) => {
      if (!prev) return prev;
      const next = { ...prev, ...patch };
      void saveAppSettings(next).catch(() => {});
      return next;
    });
  };

  const updateThresholds = (patch: Partial<ThermalThresholds>) => {
    setThresholds((prev) => {
      const next = { ...prev, ...patch };
      thresholdsRef.current = next;
      persistThresholds(next);
      syncSettingsPatch({
        cpuWarnC: next.cpuWarn,
        cpuCritC: next.cpuCrit,
        gpuWarnC: next.gpuWarn,
        gpuCritC: next.gpuCrit,
        ssdWarnC: next.ssdWarn,
        ssdCritC: next.ssdCrit,
      });
      return next;
    });
  };

  const poll = useCallback(async (forceWmi = false) => {
    if (inFlightRef.current && !forceWmi) return;
    inFlightRef.current = true;
    try {
      const res = await getThermalSnapshot(forceWmi);
      if (!mountedRef.current) return;
      setSnap(res);
      setTimeLabels((prev) => [...prev.slice(-39), res.sampledAt]);
      setMinMax((prev) => {
        const next = { ...prev };
        for (const s of res.sensors) {
          const cur = next[s.id];
          next[s.id] = cur
            ? { min: Math.min(cur.min, s.tempC), max: Math.max(cur.max, s.tempC) }
            : { min: s.tempC, max: s.tempC };
        }
        return next;
      });
      setHistory((prev) => {
        const next = { ...prev };
        for (const s of res.sensors) {
          const arr = next[s.id] ?? [];
          next[s.id] = [...arr.slice(-39), s.tempC];
        }
        return next;
      });

      const tNow = thresholdsRef.current;
      const hasCrit = res.sensors.some((s) => s.tempC >= getSensorLimits(s, tNow).crit);
      if (hasCrit && tNow.soundEnabled && Date.now() - lastAlertPlayedRef.current > 15000) {
        lastAlertPlayedRef.current = Date.now();
        playAlertChime();
      }
    } finally {
      inFlightRef.current = false;
      if (mountedRef.current) setLoading(false);
    }
  }, []);

  useEffect(() => {
    void poll(true);
    const id = setInterval(() => void poll(false), 2500);
    return () => clearInterval(id);
  }, [poll]);

  const activeAlerts =
    snap?.sensors
      .map((s) => {
        const lim = getSensorLimits(s, thresholds);
        if (s.tempC >= lim.crit) return { sensor: s, level: "critical" as const, limit: lim.crit };
        if (s.tempC >= lim.warn) return { sensor: s, level: "warning" as const, limit: lim.warn };
        return null;
      })
      .filter((x): x is NonNullable<typeof x> => x !== null) ?? [];

  const chartPalette = ["#22d3ee", "#34d399", "#a78bfa", "#fbbf24", "#f472b6", "#60a5fa"];
  const chartSeries = (snap?.sensors ?? []).slice(0, 6).map((s, idx) => ({
    label: s.name,
    color: chartPalette[idx % chartPalette.length],
    values: history[s.id] ?? [],
  }));

  return (
    <div className="space-y-6">
      {/* Header & Sound Toggle */}
      <div className="glass-panel rounded-2xl p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-start gap-3">
          <div className="p-2.5 rounded-xl bg-cyan-500/15 border border-cyan-500/25">
            <Thermometer className="w-5 h-5 text-cyan-400" />
          </div>
          <div>
            <h3 className="text-base font-bold text-white">
              Monitor Térmico & Alertas en Vivo
            </h3>
            <p className="text-xs text-zinc-400 mt-0.5">
              Muestreo cada 2.5s sin drivers invasivos (compatible con Vanguard, EAC y BattlEye).
              {snap ? ` Última lectura: ${snap.sampledAt}` : ""}
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={() => updateThresholds({ soundEnabled: !thresholds.soundEnabled })}
            className={`px-3 py-1.5 rounded-xl text-xs font-medium border flex items-center gap-1.5 cursor-pointer ${
              thresholds.soundEnabled
                ? "bg-amber-500/15 text-amber-200 border-amber-500/30"
                : "bg-white/5 text-zinc-300 border-white/10"
            }`}
          >
            {thresholds.soundEnabled ? (
              <Bell className="w-3.5 h-3.5 text-amber-400" />
            ) : (
              <BellOff className="w-3.5 h-3.5" />
            )}
            Alerta sonora: {thresholds.soundEnabled ? "ON" : "OFF"}
          </button>
          <button
            onClick={() => void poll(true)}
            className="px-3 py-1.5 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5" />
            Refrescar ahora
          </button>
        </div>
      </div>

      {/* Active Alerts Banner */}
      {activeAlerts.length > 0 ? (
        <div className="space-y-2">
          {activeAlerts.map(({ sensor, level, limit }) => (
            <div
              key={sensor.id}
              className={`rounded-2xl px-4 py-3 border flex items-center justify-between gap-3 text-xs ${
                level === "critical"
                  ? "bg-rose-500/15 border-rose-500/35 text-rose-200"
                  : "bg-amber-500/15 border-amber-500/35 text-amber-200"
              }`}
            >
              <span className="flex items-center gap-2 font-medium">
                {level === "critical" ? (
                  <AlertOctagon className="w-4 h-4 text-rose-400 shrink-0" />
                ) : (
                  <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0" />
                )}
                <span>
                  <strong>
                    {level === "critical" ? "TEMPERATURA CRÍTICA" : "Aviso térmico"}:
                  </strong>{" "}
                  {sensor.name} alcanzó <strong>{sensor.tempC.toFixed(1)}°C</strong> (umbral {limit}°C). Revisá flujo de aire o curva de ventiladores.
                </span>
              </span>
            </div>
          ))}
        </div>
      ) : (
        snap &&
        snap.sensors.length > 0 && (
          <div className="rounded-2xl border border-emerald-500/25 bg-emerald-500/10 px-4 py-3 text-xs text-emerald-200 flex items-center gap-2">
            <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
            Todas las temperaturas detectadas están dentro de rangos seguros.
          </div>
        )
      )}

      {/* GPU Pro Telemetry Card (NVIDIA NVML & AMD ADL) */}
      {snap?.gpuDetails && (
        <section className="glass-panel rounded-2xl p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-sm font-bold text-white flex items-center gap-2">
              <Flame className="w-4 h-4 text-emerald-400" />
              GPU Pro Live — {snap.gpuDetails.name}
              <span className="text-[10px] px-2 py-0.5 rounded bg-white/5 text-zinc-300 border border-white/10 font-mono">
                {snap.gpuDetails.vendor}
              </span>
            </h3>
            <div className="flex items-center gap-2">
              {snap.gpuDetails.hotspotTempC !== null && (
                <span className="text-xs font-mono px-2.5 py-1 rounded-lg bg-amber-500/10 text-amber-300 border border-amber-500/20">
                  Hotspot {snap.gpuDetails.hotspotTempC.toFixed(0)}°C
                </span>
              )}
              <span className="text-xs font-mono px-2.5 py-1 rounded-lg bg-emerald-500/10 text-emerald-300 border border-emerald-500/20">
                {snap.gpuDetails.tempC.toFixed(0)}°C · Carga {snap.gpuDetails.gpuUtilPercent ?? 0}%
              </span>
            </div>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-5 gap-3 text-xs">
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Ventilador</span>
              <span className="text-white font-bold text-sm">
                {snap.gpuDetails.fanPercent !== null ? `${snap.gpuDetails.fanPercent}%` : "N/D"}
              </span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Consumo</span>
              <span className="text-white font-bold text-sm">
                {snap.gpuDetails.powerW !== null ? `${snap.gpuDetails.powerW} W` : "N/D"}
                {snap.gpuDetails.powerLimitW ? ` / ${snap.gpuDetails.powerLimitW}W` : ""}
              </span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Core Clock</span>
              <span className="text-white font-bold text-sm">
                {snap.gpuDetails.coreClockMhz ? `${snap.gpuDetails.coreClockMhz} MHz` : "N/D"}
              </span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Mem Clock</span>
              <span className="text-white font-bold text-sm">
                {snap.gpuDetails.memClockMhz ? `${snap.gpuDetails.memClockMhz} MHz` : "N/D"}
              </span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">VRAM Usada</span>
              <span className="text-white font-bold text-sm">
                {snap.gpuDetails.vramTotalMb
                  ? `${snap.gpuDetails.vramUsedMb ?? 0} / ${snap.gpuDetails.vramTotalMb} MB`
                  : "N/D"}
              </span>
            </div>
          </div>
        </section>
      )}

      {/* Zero-Driver CPU Bridge Info (shown right above sensors when direct CPU package isn't exposed yet) */}
      {snap && !snap.hasDirectCpuSensor && (
        <div className="rounded-2xl border border-sky-500/20 bg-sky-500/[0.05] p-4 flex items-start gap-3 text-xs text-sky-100/90">
          <Info className="w-4 h-4 text-sky-400 shrink-0 mt-0.5" />
          <div>
            <strong className="text-white">¿Falta la temperatura directa del CPU (Ryzen Tctl / Intel DTS)?</strong> Windows bloquea la lectura térmica del procesador sin drivers Ring0 (que suelen entrar en conflicto con <strong>Riot Vanguard / EAC / BattlEye</strong>). TunigPulse no instala drivers invasivos y lee automáticamente la temp del CPU en vivo desde Shared Memory o WMI si tenés abierto <strong>MSI Afterburner</strong>, <strong>HWiNFO64</strong> (Shared Memory activado), <strong>Core Temp</strong> o <strong>LibreHardwareMonitor</strong>.
          </div>
        </div>
      )}

      {/* Sensors Grid */}
      {loading && !snap ? (
        <div className="glass-panel rounded-2xl p-10 flex items-center justify-center gap-2 text-sm text-zinc-400">
          <span className="inline-flex animate-spin">
            <Loader2 className="w-4 h-4 text-cyan-400" />
          </span>
          Leyendo sensores térmicos...
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
          {snap?.sensors.map((sensor) => {
            const lim = getSensorLimits(sensor, thresholds);
            const mm = minMax[sensor.id] ?? { min: sensor.tempC, max: sensor.tempC };
            const pct = Math.min(100, Math.max(5, Math.round((sensor.tempC / 100) * 100)));
            const isCrit = sensor.tempC >= lim.crit;
            const isWarn = !isCrit && sensor.tempC >= lim.warn;

            return (
              <div
                key={sensor.id}
                className={`glass-panel rounded-2xl p-4 space-y-3 border ${
                  isCrit
                    ? "border-rose-500/40"
                    : isWarn
                    ? "border-amber-500/35"
                    : "border-white/8"
                }`}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <span className="text-[10px] uppercase tracking-wider font-semibold text-cyan-300">
                      {sensor.category} · {sensor.source}
                    </span>
                    <h4 className="text-sm font-bold text-white truncate mt-0.5">
                      {sensor.name}
                    </h4>
                    {sensor.detail && (
                      <p className="text-[11px] text-zinc-400 truncate mt-0.5">
                        {sensor.detail}
                      </p>
                    )}
                  </div>
                  <span
                    className={`text-2xl font-bold tabular-nums shrink-0 ${
                      isCrit
                        ? "text-rose-400"
                        : isWarn
                        ? "text-amber-300"
                        : "text-emerald-300"
                    }`}
                  >
                    {sensor.tempC.toFixed(1)}°C
                  </span>
                </div>

                <div className="h-1.5 rounded-full bg-zinc-800 overflow-hidden">
                  <div
                    className={`h-full rounded-full transition-all duration-300 ${
                      isCrit
                        ? "bg-rose-400"
                        : isWarn
                        ? "bg-amber-400"
                        : "bg-cyan-400"
                    }`}
                    style={{ width: `${pct}%` }}
                  />
                </div>

                <div className="flex items-center justify-between text-[11px] text-zinc-400">
                  <span>
                    Min {mm.min.toFixed(1)}°C · Máx {mm.max.toFixed(1)}°C
                  </span>
                  <span>
                    Alerta: {lim.warn}° / {lim.crit}°C
                  </span>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Live Interactive History Chart */}
      <section className="glass-panel rounded-2xl p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-bold text-white flex items-center gap-2">
            <Gauge className="w-4 h-4 text-cyan-400" />
            Historial Interactivo de Temperaturas (Pasá el mouse para ver detalle)
          </h3>
          <span className="text-[11px] text-zinc-400">
            Línea punteada amarilla/roja = umbrales GPU
          </span>
        </div>
        <InteractiveChart
          series={chartSeries}
          minY={20}
          maxY={105}
          unit="°C"
          warnThreshold={thresholds.gpuWarn}
          critThreshold={thresholds.gpuCrit}
          xLabels={timeLabels}
          emptyText="Recolectando muestras térmicas en vivo..."
        />
      </section>

      {/* Background Watchdog & Tray Controls */}
      {appSettings && (
        <section className="glass-panel rounded-2xl p-5 space-y-3">
          <h3 className="text-sm font-bold text-white flex items-center gap-2">
            <ShieldAlert className="w-4 h-4 text-cyan-400" />
            Vigilancia en Segundo Plano & Bandeja del Sistema
          </h3>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs">
            <label className="rounded-xl bg-white/[0.02] border border-white/8 p-3.5 flex items-center justify-between gap-3 cursor-pointer">
              <div>
                <span className="font-semibold text-white block">
                  Notificaciones Windows por Temp. Crítica
                </span>
                <span className="text-[11px] text-zinc-400">
                  Te avisa por toast nativo de Windows si tu GPU, CPU o NVMe supera su umbral crítico mientras jugás.
                </span>
              </div>
              <input
                type="checkbox"
                checked={appSettings.backgroundThermalAlerts}
                onChange={(e) =>
                  syncSettingsPatch({ backgroundThermalAlerts: e.target.checked })
                }
                className="accent-cyan-400 w-4 h-4 shrink-0"
              />
            </label>

            <label className="rounded-xl bg-white/[0.02] border border-white/8 p-3.5 flex items-center justify-between gap-3 cursor-pointer">
              <div className="flex items-start gap-2">
                <Minimize2 className="w-4 h-4 text-cyan-400 shrink-0 mt-0.5" />
                <div>
                  <span className="font-semibold text-white block">
                    Minimizar a la bandeja al cerrar (X)
                  </span>
                  <span className="text-[11px] text-zinc-400">
                    Mantiene activa la vigilancia térmica y el Auto-Modo Juego al tocar la X.
                  </span>
                </div>
              </div>
              <input
                type="checkbox"
                checked={appSettings.minimizeToTrayOnClose}
                onChange={(e) =>
                  syncSettingsPatch({ minimizeToTrayOnClose: e.target.checked })
                }
                className="accent-cyan-400 w-4 h-4 shrink-0"
              />
            </label>
          </div>
        </section>
      )}

      {/* Configurable Alert Thresholds */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <h3 className="text-sm font-bold text-white flex items-center gap-2">
          <Cpu className="w-4 h-4 text-amber-400" />
          Configurar Umbrales de Alerta (°C)
        </h3>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-4 text-xs">
          <div className="rounded-xl bg-white/[0.02] border border-white/8 p-3.5 space-y-2">
            <span className="font-semibold text-white block">CPU / ACPI</span>
            <div className="flex items-center gap-2">
              <label className="text-zinc-400">Aviso:</label>
              <input
                type="number"
                value={thresholds.cpuWarn}
                onChange={(e) => updateThresholds({ cpuWarn: Number(e.target.value) })}
                className="w-16 px-2 py-1 rounded bg-[#090b10] border border-white/10 text-white font-mono"
              />
              <label className="text-zinc-400">Crítico:</label>
              <input
                type="number"
                value={thresholds.cpuCrit}
                onChange={(e) => updateThresholds({ cpuCrit: Number(e.target.value) })}
                className="w-16 px-2 py-1 rounded bg-[#090b10] border border-white/10 text-white font-mono"
              />
            </div>
          </div>

          <div className="rounded-xl bg-white/[0.02] border border-white/8 p-3.5 space-y-2">
            <span className="font-semibold text-white block">GPU</span>
            <div className="flex items-center gap-2">
              <label className="text-zinc-400">Aviso:</label>
              <input
                type="number"
                value={thresholds.gpuWarn}
                onChange={(e) => updateThresholds({ gpuWarn: Number(e.target.value) })}
                className="w-16 px-2 py-1 rounded bg-[#090b10] border border-white/10 text-white font-mono"
              />
              <label className="text-zinc-400">Crítico:</label>
              <input
                type="number"
                value={thresholds.gpuCrit}
                onChange={(e) => updateThresholds({ gpuCrit: Number(e.target.value) })}
                className="w-16 px-2 py-1 rounded bg-[#090b10] border border-white/10 text-white font-mono"
              />
            </div>
          </div>

          <div className="rounded-xl bg-white/[0.02] border border-white/8 p-3.5 space-y-2">
            <span className="font-semibold text-white block">SSD / NVMe</span>
            <div className="flex items-center gap-2">
              <label className="text-zinc-400">Aviso:</label>
              <input
                type="number"
                value={thresholds.ssdWarn}
                onChange={(e) => updateThresholds({ ssdWarn: Number(e.target.value) })}
                className="w-16 px-2 py-1 rounded bg-[#090b10] border border-white/10 text-white font-mono"
              />
              <label className="text-zinc-400">Crítico:</label>
              <input
                type="number"
                value={thresholds.ssdCrit}
                onChange={(e) => updateThresholds({ ssdCrit: Number(e.target.value) })}
                className="w-16 px-2 py-1 rounded bg-[#090b10] border border-white/10 text-white font-mono"
              />
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}

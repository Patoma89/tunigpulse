import { memo, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  BarChart3,
  ChevronDown,
  ChevronUp,
  Cpu,
  Flame,
  Gauge,
  HardDrive,
  History,
  Info,
  Loader2,
  MemoryStick,
  Play,
  Sparkles,
  Trash2,
  TrendingDown,
  TrendingUp,
} from "lucide-react";
import {
  clearBenchmarkHistory,
  deleteBenchmarkRun,
  getBenchmarkHistory,
  runExpressBenchmark,
} from "../lib/tauri";
import type { BenchmarkProgressEvent, BenchmarkResult } from "../types/system";

const LiveGpuBenchPulse = memo(function LiveGpuBenchPulse({
  active,
}: {
  active: boolean;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const W = 520;
    const H = 128;
    // Set intrinsic dimensions once per mount/effect instead of every frame.
    if (canvas.width !== W || canvas.height !== H) {
      canvas.width = W;
      canvas.height = H;
    }

    let animId = 0;
    let t = 0;

    const drawFrame = () => {
      ctx.fillStyle = "#060910";
      ctx.fillRect(0, 0, W, H);

      // Grid + shader wave visualization
      ctx.strokeStyle = "rgba(34, 211, 238, 0.12)";
      ctx.lineWidth = 1;
      for (let x = 0; x < W; x += 26) {
        ctx.beginPath();
        ctx.moveTo(x, 0);
        ctx.lineTo(x, H);
        ctx.stroke();
      }
      for (let y = 0; y < H; y += 26) {
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(W, y);
        ctx.stroke();
      }

      for (let layer = 0; layer < 3; layer++) {
        ctx.beginPath();
        ctx.strokeStyle =
          layer === 0 ? "#22d3ee" : layer === 1 ? "#34d399" : "#a78bfa";
        ctx.lineWidth = layer === 0 ? 2.6 : 1.7;

        for (let x = 0; x <= W; x += 4) {
          const y =
            H / 2 +
            Math.sin(x * 0.022 + t * (1.2 + layer * 0.45) + layer) * (20 + layer * 6) +
            Math.cos(x * 0.05 - t * 1.4) * 10;
          if (x === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.stroke();
      }
    };

    if (!active) {
      drawFrame();
      return;
    }

    const animate = () => {
      t += 0.08;
      drawFrame();
      animId = requestAnimationFrame(animate);
    };

    animId = requestAnimationFrame(animate);
    return () => cancelAnimationFrame(animId);
  }, [active]);

  return (
    <canvas
      ref={canvasRef}
      className="w-full h-28 rounded-xl border border-cyan-500/25 block"
    />
  );
});

function DeltaPill({
  label,
  current,
  baseline,
  inverseBetter = false,
  suffix = "",
}: {
  label: string;
  current: number;
  baseline: number;
  inverseBetter?: boolean;
  suffix?: string;
}) {
  if (!Number.isFinite(baseline) || baseline <= 0 || !Number.isFinite(current)) {
    return null;
  }
  const diff = current - baseline;
  const pct = (diff / baseline) * 100;
  const absDiff = Math.abs(diff);
  const improved = inverseBetter ? diff < -0.5 : pct > 0.5;
  const degraded = inverseBetter ? diff > 0.5 : pct < -0.5;

  const displayText = suffix
    ? `${diff > 0 ? "+" : ""}${diff.toFixed(1)}${suffix}`
    : `${pct > 0 ? "+" : ""}${pct.toFixed(1)}%`;

  return (
    <div
      className={`rounded-xl px-3 py-2 border text-xs flex items-center justify-between gap-2 ${
        improved
          ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-200"
          : degraded
          ? "bg-rose-500/10 border-rose-500/30 text-rose-200"
          : "bg-white/[0.03] border-white/10 text-zinc-300"
      }`}
    >
      <span className="text-zinc-400">{label}</span>
      <span className="font-mono font-bold flex items-center gap-1">
        {improved ? (
          <TrendingUp className="w-3.5 h-3.5 text-emerald-400" />
        ) : degraded ? (
          <TrendingDown className="w-3.5 h-3.5 text-rose-400" />
        ) : null}
        {absDiff < 0.05 && !suffix ? "0.0%" : displayText}
      </span>
    </div>
  );
}

function CompareBar({
  label,
  current,
  baseline,
  color,
}: {
  label: string;
  current: number;
  baseline?: number;
  color: string;
}) {
  const maxVal = Math.max(current, baseline ?? 0, 1);
  const curPct = Math.min(100, Math.round((current / maxVal) * 100));
  const basePct = baseline
    ? Math.min(100, Math.round((baseline / maxVal) * 100))
    : 0;

  return (
    <div className="space-y-1.5 text-xs">
      <div className="flex items-center justify-between">
        <span className="text-zinc-300 font-medium">{label}</span>
        <span className="font-mono text-white">
          {current.toLocaleString()}
          {baseline !== undefined && (
            <span className="text-zinc-500 ml-1.5">
              vs {baseline.toLocaleString()}
            </span>
          )}
        </span>
      </div>
      <div className="space-y-1">
        <div className="h-2 rounded-full bg-zinc-800 overflow-hidden">
          <div
            className="h-full rounded-full transition-all duration-500"
            style={{ width: `${curPct}%`, backgroundColor: color }}
          />
        </div>
        {baseline !== undefined && (
          <div className="h-1.5 rounded-full bg-zinc-900 overflow-hidden">
            <div
              className="h-full rounded-full bg-zinc-500/70 transition-all duration-500"
              style={{ width: `${basePct}%` }}
            />
          </div>
        )}
      </div>
    </div>
  );
}

export function BenchmarkView() {
  const [history, setHistory] = useState<BenchmarkResult[]>([]);
  const [noteInput, setNoteInput] = useState("");
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<BenchmarkProgressEvent>({
    stage: "idle",
    percent: 0,
    message: "Listo para evaluar CPU, GPU DirectX 12, SSD y Red.",
  });
  const [baselineId, setBaselineId] = useState<string | null>(null);
  const [showScoringGuide, setShowScoringGuide] = useState<boolean>(true);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    void getBenchmarkHistory()
      .then((items) => setHistory(items))
      .catch(() => {});
  }, []);

  useEffect(() => {
    const unlistenPromise = listen<BenchmarkProgressEvent>(
      "benchmark-progress",
      (event) => {
        setProgress(event.payload);
      }
    );
    return () => {
      void unlistenPromise.then((u) => u());
    };
  }, []);

  const latest = history[0] ?? null;
  const baseline = useMemo(() => {
    if (!latest || history.length < 2) return null;
    if (baselineId) {
      const found = history.find((r) => r.id === baselineId);
      if (found && found.id !== latest.id) return found;
    }
    const latestVer = latest.scoringVersion ?? 1;
    return (
      history.find(
        (r) => r.id !== latest.id && (r.scoringVersion ?? 1) === latestVer
      ) ?? null
    );
  }, [history, baselineId, latest]);

  const handleRun = async () => {
    if (running) return;
    setRunning(true);
    setErrorMsg(null);
    setProgress({
      stage: "cpu",
      percent: 5,
      message: "Iniciando Benchmark Express...",
    });
    try {
      const res = await runExpressBenchmark(noteInput);
      setHistory((prev) => [res, ...prev.filter((x) => x.id !== res.id)].slice(0, 20));
      setNoteInput("");
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setRunning(false);
    }
  };

  const handleDelete = async (id: string) => {
    try {
      const updated = await deleteBenchmarkRun(id);
      setHistory(updated);
      if (baselineId === id) setBaselineId(null);
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleClear = async () => {
    try {
      await clearBenchmarkHistory();
      setHistory([]);
      setBaselineId(null);
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  return (
    <div className="space-y-6">
      {/* Launcher Banner */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-start gap-3">
            <div className="p-2.5 rounded-xl bg-cyan-500/15 border border-cyan-500/25">
              <Gauge className="w-5 h-5 text-cyan-400" />
            </div>
            <div>
              <h3 className="text-base font-bold text-white">
                Benchmark de Hardware Real (CPU + GPU DX12 + RAM + SSD/NVMe)
              </h3>
              <p className="text-xs text-zinc-400 mt-0.5">
                100% Hardware (sin internet/caché) · Warmup de relojes + Mediana de 3 pasadas para resultados consistentes y comparables contra el mercado.
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={noteInput}
              disabled={running}
              onChange={(e) => setNoteInput(e.target.value)}
              placeholder="Etiqueta (ej: Con XMP + ReBAR)"
              className="px-3 py-2 rounded-xl bg-[#090c12] border border-white/10 text-xs text-white w-56 focus:outline-none focus:border-cyan-500/50"
            />
            <button
              disabled={running}
              onClick={() => void handleRun()}
              className="px-5 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-50 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
            >
              {running ? (
                <span className="inline-flex animate-spin">
                  <Loader2 className="w-4 h-4" />
                </span>
              ) : (
                <Play className="w-4 h-4" />
              )}
              {running ? "Midiendo..." : "Iniciar Benchmark (~12s)"}
            </button>
          </div>
        </div>

        {running && (
          <div className="space-y-3 pt-2 border-t border-white/8">
            <div className="flex items-center justify-between text-xs">
              <span className="text-cyan-300 font-medium">{progress.message}</span>
              <span className="font-mono text-white font-bold">{progress.percent}%</span>
            </div>
            <div className="h-2 rounded-full bg-zinc-800 overflow-hidden">
              <div
                className="h-full rounded-full bg-gradient-to-r from-cyan-400 to-emerald-400 transition-all duration-300"
                style={{ width: `${progress.percent}%` }}
              />
            </div>
            <LiveGpuBenchPulse active={progress.stage === "gpu"} />
          </div>
        )}

        {errorMsg && (
          <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 p-3 text-xs text-rose-200">
            {errorMsg}
          </div>
        )}
      </section>

      {latest && (
        <>
          {/* Hero Score + Before vs After */}
          <section className="glass-panel rounded-2xl p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div className="flex items-center gap-4">
                <div className="w-20 h-20 rounded-2xl bg-gradient-to-br from-cyan-500/20 to-emerald-500/20 border border-cyan-400/35 flex flex-col items-center justify-center shrink-0">
                  <span className="text-2xl font-extrabold text-white tabular-nums">
                    {latest.overallScore.toLocaleString()}
                  </span>
                  <span className="text-[10px] text-cyan-300 font-bold uppercase tracking-wider">
                    SCORE
                  </span>
                </div>
                <div>
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="px-2.5 py-0.5 rounded-full text-xs font-bold bg-emerald-500/15 text-emerald-300 border border-emerald-500/25 flex items-center gap-1">
                      <Sparkles className="w-3.5 h-3.5" />
                      {latest.tierLabel}
                    </span>
                    {latest.note && (
                      <span className="px-2.5 py-0.5 rounded-full text-xs bg-white/5 text-zinc-200 border border-white/10">
                        {latest.note}
                      </span>
                    )}
                  </div>
                  <p className="text-xs text-zinc-400 mt-1.5">
                    Última corrida: {latest.timestamp} · Duración {latest.durationSecs}s · Podés incluir este puntaje en tu Spec Card PNG.
                  </p>
                </div>
              </div>
            </div>

            {baseline && (
              <div className="pt-3 border-t border-white/8 space-y-2.5">
                <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                  <span className="font-semibold text-cyan-200">
                    Comparador Antes vs. Después (vs.{" "}
                    {baseline.note ? `"${baseline.note}"` : baseline.timestamp})
                  </span>
                  <span className="text-zinc-500">
                    Seleccioná cualquier corrida del historial abajo para comparar
                  </span>
                </div>
                <div className="grid grid-cols-2 sm:grid-cols-6 gap-2">
                  <DeltaPill
                    label="Score Global"
                    current={latest.overallScore}
                    baseline={baseline.overallScore}
                  />
                  <DeltaPill
                    label="CPU"
                    current={latest.cpuScore ?? latest.cpuMultiScore}
                    baseline={baseline.cpuScore ?? baseline.cpuMultiScore}
                  />
                  <DeltaPill
                    label="GPU DX12"
                    current={latest.gpuScore}
                    baseline={baseline.gpuScore}
                  />
                  {(latest.ramScore ?? 0) > 0 && (baseline.ramScore ?? 0) > 0 && (
                    <DeltaPill
                      label="RAM"
                      current={latest.ramScore ?? 0}
                      baseline={baseline.ramScore ?? 0}
                    />
                  )}
                  <DeltaPill
                    label="SSD"
                    current={latest.ssdScore}
                    baseline={baseline.ssdScore}
                  />
                  {latest.gpuPeakTempC !== null &&
                    baseline.gpuPeakTempC !== null && (
                      <DeltaPill
                        label="Temp Pico GPU"
                        current={latest.gpuPeakTempC}
                        baseline={baseline.gpuPeakTempC}
                        inverseBetter
                        suffix="°C"
                      />
                    )}
                </div>
              </div>
            )}
          </section>

          {/* 4 Subsystem Detail Cards */}
          <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-4 gap-4">
            {/* CPU */}
            <div className="glass-panel rounded-2xl p-4 space-y-3">
              <div className="flex items-center justify-between">
                <span className="text-xs font-bold text-cyan-300 flex items-center gap-1.5">
                  <Cpu className="w-4 h-4" />
                  Procesador
                </span>
                <span className="text-[11px] text-zinc-400 font-mono">
                  {(latest.cpuScore ?? latest.cpuMultiScore).toLocaleString()} pts · {latest.cpuThreadsUsed} hilos
                </span>
              </div>
              <div className="grid grid-cols-2 gap-2 text-xs">
                <div className="rounded-xl bg-white/[0.03] p-2.5 border border-white/6">
                  <span className="text-zinc-500 block">Single-Core</span>
                  <strong className="text-lg text-white tabular-nums">
                    {latest.cpuSingleScore.toLocaleString()}
                  </strong>
                </div>
                <div className="rounded-xl bg-white/[0.03] p-2.5 border border-white/6">
                  <span className="text-zinc-500 block">Multi-Core</span>
                  <strong className="text-lg text-cyan-300 tabular-nums">
                    {latest.cpuMultiScore.toLocaleString()}
                  </strong>
                </div>
              </div>
            </div>

            {/* GPU DX12 */}
            <div className="glass-panel rounded-2xl p-4 space-y-3">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-bold text-emerald-300 flex items-center gap-1.5">
                  <Flame className="w-4 h-4" />
                  GPU ({latest.gpuBackend})
                </span>
                {latest.gpuPeakTempC !== null && (
                  <span className="text-[11px] px-2 py-0.5 rounded bg-amber-500/15 text-amber-300 font-mono">
                    Pico {latest.gpuPeakTempC.toFixed(0)}°C
                  </span>
                )}
              </div>
              {latest.gpuAvailable ? (
                <>
                  <div>
                    <strong className="text-2xl text-white tabular-nums">
                      {latest.gpuScore.toLocaleString()}
                    </strong>
                    <p className="text-[11px] text-zinc-400 truncate mt-0.5">
                      {latest.gpuName}
                    </p>
                  </div>
                  <div className="flex items-center justify-between text-[11px] text-zinc-300 pt-1 border-t border-white/6 font-mono">
                    <span>{latest.gpuGflopsEst.toFixed(0)} GFLOPS est.</span>
                    <span>VRAM {latest.gpuVramBwGbps.toFixed(1)} GB/s</span>
                  </div>
                </>
              ) : (
                <p className="text-xs text-amber-300">
                  {latest.gpuError ?? "GPU DirectX 12 no disponible."}
                </p>
              )}
            </div>

            {/* SSD */}
            <div className="glass-panel rounded-2xl p-4 space-y-3">
              <div className="flex items-center justify-between">
                <span className="text-xs font-bold text-violet-300 flex items-center gap-1.5">
                  <HardDrive className="w-4 h-4" />
                  Disco Principal
                </span>
                <span className="text-xs font-mono text-white font-bold">
                  {latest.ssdScore.toLocaleString()} pts
                </span>
              </div>
              <div className="space-y-1.5 text-xs">
                <div className="flex justify-between">
                  <span className="text-zinc-400">Lectura Sec.</span>
                  <strong className="font-mono text-white">
                    {latest.ssdSeqReadMbps.toFixed(0)} MB/s
                  </strong>
                </div>
                <div className="flex justify-between">
                  <span className="text-zinc-400">Escritura Sec.</span>
                  <strong className="font-mono text-white">
                    {latest.ssdSeqWriteMbps.toFixed(0)} MB/s
                  </strong>
                </div>
                <div className="flex justify-between">
                  <span className="text-zinc-400">Lectura 4K Aleat.</span>
                  <strong className="font-mono text-violet-300">
                    {latest.ssdRand4kMbps.toFixed(1)} MB/s
                  </strong>
                </div>
              </div>
            </div>

            {/* RAM */}
            <div className="glass-panel rounded-2xl p-4 space-y-3">
              <div className="flex items-center justify-between">
                <span className="text-xs font-bold text-amber-300 flex items-center gap-1.5">
                  <MemoryStick className="w-4 h-4" />
                  Memoria RAM
                </span>
                <span className="text-xs font-mono text-white font-bold">
                  {(latest.ramScore ?? 0).toLocaleString()} pts
                </span>
              </div>
              <div className="grid grid-cols-2 gap-2 text-xs">
                <div className="rounded-xl bg-white/[0.03] p-2.5 border border-white/6">
                  <span className="text-zinc-500 block">Ancho Banda</span>
                  <strong className="text-base text-white tabular-nums">
                    {latest.ramBwGbps ? `${latest.ramBwGbps.toFixed(1)} GB/s` : "N/D"}
                  </strong>
                </div>
                <div className="rounded-xl bg-white/[0.03] p-2.5 border border-white/6">
                  <span className="text-zinc-500 block">Latencia Real</span>
                  <strong className="text-base text-amber-300 tabular-nums">
                    {latest.ramLatencyNs ? `${latest.ramLatencyNs.toFixed(1)} ns` : "N/D"}
                  </strong>
                </div>
              </div>
            </div>
          </div>

          {/* Market Reference Ranking */}
          <section className="glass-panel rounded-2xl p-5 space-y-4">
            <div>
              <h3 className="text-sm font-bold text-white flex items-center gap-2">
                <BarChart3 className="w-4 h-4 text-emerald-400" />
                Ranking vs. Referencias del Mercado (Escala Fija v3)
              </h3>
              <p className="text-[11px] text-zinc-400 mt-0.5">
                Posición aproximada de tu CPU y GPU comparada contra hardware de referencia calibrado en TunigPulse.
              </p>
            </div>

            <div className="grid grid-cols-1 lg:grid-cols-2 gap-5 text-xs">
              {(() => {
                const gpuRefs = [
                  { name: "Intel UHD / Integrada", score: 450, isYou: false },
                  { name: "NVIDIA T400 (Oficina)", score: 950, isYou: false },
                  { name: "GTX 1650 / RTX 3050", score: 3200, isYou: false },
                  { name: "RTX 3060 / RTX 4060", score: 7000, isYou: false },
                  { name: "RTX 4070 / RX 7800 XT", score: 12500, isYou: false },
                  { name: "RTX 3090 / RTX 4080", score: 17500, isYou: false },
                  { name: "RTX 4090", score: 30000, isYou: false },
                  {
                    name: `TU GPU (${latest.gpuName})`,
                    score: latest.gpuScore,
                    isYou: true,
                  },
                ].sort((a, b) => b.score - a.score);
                const maxGpu = Math.max(30000, ...gpuRefs.map((r) => r.score));

                return (
                  <div className="space-y-2">
                    <span className="text-[11px] font-bold uppercase tracking-wider text-emerald-300 block">
                      Ranking GPU DirectX 12
                    </span>
                    {gpuRefs.map((row) => {
                      const pct = Math.min(100, Math.max(3, Math.round((row.score / maxGpu) * 100)));
                      return (
                        <div key={row.name} className="space-y-1">
                          <div className="flex items-center justify-between gap-2">
                            <span
                              className={`truncate ${
                                row.isYou ? "font-bold text-white" : "text-zinc-400"
                              }`}
                            >
                              {row.name}
                            </span>
                            <span
                              className={`font-mono shrink-0 ${
                                row.isYou ? "text-emerald-300 font-bold" : "text-zinc-400"
                              }`}
                            >
                              {row.score.toLocaleString()}
                            </span>
                          </div>
                          <div className="h-1.5 rounded-full bg-zinc-800/90 overflow-hidden">
                            <div
                              className={`h-full rounded-full ${
                                row.isYou ? "bg-emerald-400" : "bg-zinc-600/80"
                              }`}
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                        </div>
                      );
                    })}
                  </div>
                );
              })()}

              {(() => {
                const myCpu = latest.cpuScore ?? latest.cpuMultiScore;
                const cpuRefs = [
                  { name: "Core i3 / Ryzen 3 Oficina", score: 3400, isYou: false },
                  { name: "Ryzen 5 5600 / i5-12400F", score: 5700, isYou: false },
                  { name: "Ryzen 7 9800X3D (8C/16T)", score: 8500, isYou: false },
                  { name: "Core i7-14700 (20C/28T)", score: 10000, isYou: false },
                  { name: "Ryzen 9 9950X / i9-14900K", score: 13500, isYou: false },
                  { name: `TU CPU (${latest.cpuThreadsUsed} hilos)`, score: myCpu, isYou: true },
                ].sort((a, b) => b.score - a.score);
                const maxCpu = Math.max(13500, ...cpuRefs.map((r) => r.score));

                return (
                  <div className="space-y-2">
                    <span className="text-[11px] font-bold uppercase tracking-wider text-cyan-300 block">
                      Ranking CPU (Single + Multi)
                    </span>
                    {cpuRefs.map((row) => {
                      const pct = Math.min(100, Math.max(4, Math.round((row.score / maxCpu) * 100)));
                      return (
                        <div key={row.name} className="space-y-1">
                          <div className="flex items-center justify-between gap-2">
                            <span
                              className={`truncate ${
                                row.isYou ? "font-bold text-white" : "text-zinc-400"
                              }`}
                            >
                              {row.name}
                            </span>
                            <span
                              className={`font-mono shrink-0 ${
                                row.isYou ? "text-cyan-300 font-bold" : "text-zinc-400"
                              }`}
                            >
                              {row.score.toLocaleString()}
                            </span>
                          </div>
                          <div className="h-1.5 rounded-full bg-zinc-800/90 overflow-hidden">
                            <div
                              className={`h-full rounded-full ${
                                row.isYou ? "bg-cyan-400" : "bg-zinc-600/80"
                              }`}
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                        </div>
                      );
                    })}
                  </div>
                );
              })()}
            </div>
          </section>

          {/* Visual Comparison Bars + History */}
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <section className="glass-panel rounded-2xl p-5 space-y-4">
              <h3 className="text-sm font-bold text-white flex items-center gap-2">
                <Activity className="w-4 h-4 text-cyan-400" />
                Desglose Visual {baseline ? "(Última vs. Referencia)" : ""}
              </h3>
              <div className="space-y-3">
                <CompareBar
                  label="CPU Combinado (S+M)"
                  current={latest.cpuScore ?? latest.cpuMultiScore}
                  baseline={baseline ? baseline.cpuScore ?? baseline.cpuMultiScore : undefined}
                  color="#22d3ee"
                />
                <CompareBar
                  label="GPU DirectX 12"
                  current={latest.gpuScore}
                  baseline={baseline?.gpuScore}
                  color="#34d399"
                />
                <CompareBar
                  label="Memoria RAM"
                  current={latest.ramScore ?? 0}
                  baseline={baseline?.ramScore}
                  color="#fbbf24"
                />
                <CompareBar
                  label="Almacenamiento SSD"
                  current={latest.ssdScore}
                  baseline={baseline?.ssdScore}
                  color="#a78bfa"
                />
              </div>
            </section>

            <section className="glass-panel rounded-2xl p-5 space-y-3">
              <div className="flex items-center justify-between">
                <h3 className="text-sm font-bold text-white flex items-center gap-2">
                  <History className="w-4 h-4 text-amber-400" />
                  Historial de Corridas ({history.length})
                </h3>
                {history.length > 0 && (
                  <button
                    onClick={() => void handleClear()}
                    className="text-[11px] text-zinc-400 hover:text-rose-300 cursor-pointer"
                  >
                    Limpiar todo
                  </button>
                )}
              </div>

              <div className="space-y-2 max-h-64 overflow-y-auto pr-1">
                {history.map((run, idx) => {
                  const isLatest = idx === 0;
                  const isSelectedBase = baseline?.id === run.id;
                  return (
                    <div
                      key={run.id}
                      className={`rounded-xl p-3 border text-xs flex items-center justify-between gap-2 ${
                        isLatest
                          ? "bg-cyan-500/10 border-cyan-500/30"
                          : isSelectedBase
                          ? "bg-amber-500/10 border-amber-500/30"
                          : "bg-white/[0.02] border-white/8"
                      }`}
                    >
                      <div className="min-w-0">
                        <div className="flex items-center gap-2">
                          <strong className="text-white font-mono">
                            {run.overallScore.toLocaleString()} pts
                          </strong>
                          {run.note && (
                            <span className="px-1.5 py-0.5 rounded bg-white/5 text-cyan-200 truncate">
                              {run.note}
                            </span>
                          )}
                          {isLatest && (
                            <span className="text-[10px] text-cyan-300 font-bold">
                              ÚLTIMA
                            </span>
                          )}
                          {(run.scoringVersion ?? 1) < (latest?.scoringVersion ?? 2) && (
                            <span className="text-[10px] px-1.5 py-0.5 rounded bg-zinc-700/60 text-zinc-300">
                              Fórmula anterior
                            </span>
                          )}
                        </div>
                        <p className="text-[11px] text-zinc-400 font-mono truncate">
                          {run.timestamp} · CPU {run.cpuScore ?? run.cpuMultiScore} · GPU {run.gpuScore}
                          {run.ramScore ? ` · RAM ${run.ramScore}` : ""} · SSD {run.ssdScore}
                        </p>
                      </div>

                      <div className="flex items-center gap-1.5 shrink-0">
                        {!isLatest && (
                          <button
                            onClick={() => setBaselineId(run.id)}
                            className={`px-2 py-1 rounded-lg text-[11px] border cursor-pointer ${
                              isSelectedBase
                                ? "bg-amber-500/20 text-amber-200 border-amber-500/40"
                                : "bg-white/5 text-zinc-300 border-white/10 hover:bg-white/10"
                            }`}
                          >
                            Comparar
                          </button>
                        )}
                        <button
                          onClick={() => void handleDelete(run.id)}
                          title="Eliminar corrida"
                          className="p-1.5 rounded-lg hover:bg-rose-500/20 text-zinc-500 hover:text-rose-300 cursor-pointer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </section>
          </div>
        </>
      )}

      {/* Scoring & Tier Reference Guide */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <button
          onClick={() => setShowScoringGuide((v) => !v)}
          className="w-full flex items-center justify-between gap-3 text-left cursor-pointer"
        >
          <div className="flex items-center gap-2">
            <Info className="w-4 h-4 text-cyan-400 shrink-0" />
            <div>
              <h3 className="text-sm font-bold text-white">
                ¿Cómo se miden los puntajes y categorías (Escala Fija Hardware v3)?
              </h3>
              <p className="text-[11px] text-zinc-400">
                Warmup previo + mediana de 3 pasadas (sin internet ni caché RAM en SSD) con regla anti-cuello de botella por GPU.
              </p>
            </div>
          </div>
          {showScoringGuide ? (
            <ChevronUp className="w-4 h-4 text-zinc-400 shrink-0" />
          ) : (
            <ChevronDown className="w-4 h-4 text-zinc-400 shrink-0" />
          )}
        </button>

        {showScoringGuide && (
          <div className="space-y-4 pt-2 border-t border-white/8 text-xs">
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-2.5">
              <div className="rounded-xl bg-white/[0.02] border border-white/8 p-3 space-y-1">
                <span className="font-bold text-emerald-300 block">
                  GPU DirectX 12 · 45%
                </span>
                <p className="text-[11px] text-zinc-400">
                  900ms de warmup + compute shader FP32 de 262K hilos (GFLOPS) + ancho de banda VRAM real (64 MB).
                </p>
              </div>
              <div className="rounded-xl bg-white/[0.02] border border-white/8 p-3 space-y-1">
                <span className="font-bold text-cyan-300 block">
                  CPU (Single + Multi) · 30%
                </span>
                <p className="text-[11px] text-zinc-400">
                  Warmup turbo + mediana de 3 pasadas en 1 hilo y todos los hilos disponibles.
                </p>
              </div>
              <div className="rounded-xl bg-white/[0.02] border border-white/8 p-3 space-y-1">
                <span className="font-bold text-amber-300 block">
                  Memoria RAM · 15%
                </span>
                <p className="text-[11px] text-zinc-400">
                  Streaming multihilo de 192 MB (GB/s) + latencia pointer-chase sobre 128 MB (ns).
                </p>
              </div>
              <div className="rounded-xl bg-white/[0.02] border border-white/8 p-3 space-y-1">
                <span className="font-bold text-violet-300 block">
                  SSD / NVMe Directo · 10%
                </span>
                <p className="text-[11px] text-zinc-400">
                  I/O físico sin caché de Windows (NO_BUFFERING): lectura, escritura y random 4K.
                </p>
              </div>
            </div>

            <div className="space-y-3">
              {[
                {
                  groupTitle: "Equipos con GPU Gaming (GPU DX12 ≥ 2,000 pts)",
                  rows: [
                    {
                      name: "Entusiasta / 4K Extreme",
                      globalReq: "11,000+",
                      desc: "Tope de gama (RTX 3090 / 4070 Ti / 4080 / 4090 / 7900+) para 1440p Ultra / 4K.",
                    },
                    {
                      name: "Gaming High-End (1440p)",
                      globalReq: "8,000 – 10,999",
                      desc: "1080p/1440p fluidos en calidad Alta/Ultra en títulos AAA modernos.",
                    },
                    {
                      name: "Gaming Competitivo (1080p)",
                      globalReq: "5,000 – 7,999",
                      desc: "1080p sólidos a +120 FPS en competitivos y buen margen en AAA.",
                    },
                    {
                      name: "Esports / Gaming 1080p Entrada",
                      globalReq: "< 5,000",
                      desc: "Ideal para CS2, Valorant, LoL y AAA en calidad media/baja 1080p.",
                    },
                  ],
                },
                {
                  groupTitle: "Equipos con GPU Básica / Oficina (GPU DX12 < 2,000 pts)",
                  rows: [
                    {
                      name: "Workstation / Productividad (GPU básica)",
                      globalReq: "3,000+",
                      desc: "CPU y SSD muy rápidos, pero placa básica/oficina (ej. T400 o integrada) que limita en 3D.",
                    },
                    {
                      name: "Oficina / Entrada",
                      globalReq: "< 3,000",
                      desc: "Uso diario, navegación, estudio, oficina y juegos muy livianos.",
                    },
                  ],
                },
              ].map((group) => (
                <div key={group.groupTitle} className="space-y-1.5">
                  <h4 className="text-[11px] font-bold uppercase tracking-wider text-zinc-400">
                    {group.groupTitle}
                  </h4>
                  <div className="space-y-1.5">
                    {group.rows.map((row) => {
                      const isCurrent = latest?.tierLabel === row.name;
                      return (
                        <div
                          key={row.name}
                          className={`rounded-xl px-3.5 py-2.5 border flex flex-wrap items-center justify-between gap-2 ${
                            isCurrent
                              ? "bg-cyan-500/12 border-cyan-400/40"
                              : "bg-white/[0.02] border-white/8"
                          }`}
                        >
                          <div className="min-w-0 flex-1 space-y-0.5">
                            <div className="flex flex-wrap items-center gap-2">
                              <span className="font-bold text-white">{row.name}</span>
                              {isCurrent && (
                                <span className="px-1.5 py-0.5 rounded bg-cyan-500 text-slate-950 text-[10px] font-extrabold">
                                  TU PC
                                </span>
                              )}
                            </div>
                            <p className="text-[11px] text-zinc-400">{row.desc}</p>
                          </div>
                          <span className="px-2.5 py-1 rounded-lg bg-white/5 border border-white/10 font-mono text-cyan-300 font-semibold shrink-0">
                            Score: {row.globalReq}
                          </span>
                        </div>
                      );
                    })}
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}
      </section>
    </div>
  );
}

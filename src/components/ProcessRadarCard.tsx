import { memo, useMemo, useState } from "react";
import { Activity, Lock, Shield, XCircle } from "lucide-react";
import { terminateUserProcess } from "../lib/tauri";
import type { TopProcessInfo } from "../types/system";

interface ProcessRadarCardProps {
  processes: TopProcessInfo[];
  onProcessClosed?: () => void;
}

export const ProcessRadarCard = memo(function ProcessRadarCard({
  processes,
  onProcessClosed,
}: ProcessRadarCardProps) {
  const [sortBy, setSortBy] = useState<"cpu" | "ram">("cpu");
  const [closingPid, setClosingPid] = useState<number | null>(null);
  const [feedback, setFeedback] = useState<{ ok: boolean; msg: string } | null>(
    null
  );

  const sorted = useMemo(() => {
    const copy = [...processes];
    copy.sort((a, b) =>
      sortBy === "cpu"
        ? b.cpuPercent - a.cpuPercent || b.memoryMb - a.memoryMb
        : b.memoryMb - a.memoryMb || b.cpuPercent - a.cpuPercent
    );
    return copy.slice(0, 5);
  }, [processes, sortBy]);

  const handleTerminate = async (proc: TopProcessInfo) => {
    if (!proc.canClose || closingPid !== null) return;
    setClosingPid(proc.pid);
    setFeedback(null);
    try {
      const msg = await terminateUserProcess(proc.pid, proc.name);
      setFeedback({ ok: true, msg });
      onProcessClosed?.();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setClosingPid(null);
    }
  };

  return (
    <section className="glass-panel rounded-2xl p-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Activity className="w-4 h-4 text-cyan-400" />
          <div>
            <h3 className="text-sm font-bold text-white">
              Radar de Procesos Pesados (En Vivo)
            </h3>
            <p className="text-[11px] text-zinc-400">
              Detecta qué te está comiendo CPU o RAM; procesos de Windows, Discord, OBS y Anti-Cheats están protegidos.
            </p>
          </div>
        </div>

        <div className="flex items-center gap-1 bg-white/5 p-1 rounded-xl border border-white/8 text-[11px]">
          <button
            onClick={() => setSortBy("cpu")}
            className={`px-2.5 py-1 rounded-lg font-semibold cursor-pointer ${
              sortBy === "cpu"
                ? "bg-cyan-500/20 text-cyan-200"
                : "text-zinc-400 hover:text-zinc-200"
            }`}
          >
            Top CPU
          </button>
          <button
            onClick={() => setSortBy("ram")}
            className={`px-2.5 py-1 rounded-lg font-semibold cursor-pointer ${
              sortBy === "ram"
                ? "bg-emerald-500/20 text-emerald-200"
                : "text-zinc-400 hover:text-zinc-200"
            }`}
          >
            Top RAM
          </button>
        </div>
      </div>

      {feedback && (
        <div
          className={`rounded-xl px-3 py-2 text-xs border ${
            feedback.ok
              ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-200"
              : "bg-rose-500/10 border-rose-500/30 text-rose-200"
          }`}
        >
          {feedback.msg}
        </div>
      )}

      {sorted.length === 0 ? (
        <p className="text-xs text-zinc-500 py-2">Midiendo procesos activos...</p>
      ) : (
        <div className="space-y-1.5">
          {sorted.map((proc) => {
            const pct =
              sortBy === "cpu"
                ? Math.min(100, Math.round(proc.cpuPercent))
                : Math.min(100, Math.round((proc.memoryMb / 2048) * 100));
            return (
              <div
                key={proc.pid}
                className="rounded-xl bg-white/[0.02] border border-white/6 px-3 py-2 flex items-center justify-between gap-3 text-xs"
              >
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-semibold text-zinc-100 truncate">
                      {proc.name}{" "}
                      <span className="text-[10px] text-zinc-500 font-mono">
                        #{proc.pid}
                      </span>
                    </span>
                    <span className="font-mono text-[11px] text-zinc-300 shrink-0">
                      <strong className="text-cyan-300">
                        {proc.cpuPercent.toFixed(1)}%
                      </strong>{" "}
                      CPU ·{" "}
                      <strong className="text-emerald-300">
                        {proc.memoryMb >= 1024
                          ? `${(proc.memoryMb / 1024).toFixed(2)} GB`
                          : `${proc.memoryMb.toFixed(0)} MB`}
                      </strong>
                    </span>
                  </div>
                  <div className="h-1 rounded-full bg-zinc-800 overflow-hidden">
                    <div
                      className={`h-full rounded-full transition-all duration-300 ${
                        sortBy === "cpu" ? "bg-cyan-400" : "bg-emerald-400"
                      }`}
                      style={{ width: `${Math.max(4, pct)}%` }}
                    />
                  </div>
                </div>

                {proc.canClose ? (
                  <button
                    disabled={closingPid === proc.pid}
                    onClick={() => void handleTerminate(proc)}
                    className="px-2.5 py-1 rounded-lg bg-rose-500/15 hover:bg-rose-500/30 text-rose-200 border border-rose-500/25 text-[11px] font-semibold flex items-center gap-1 cursor-pointer shrink-0"
                  >
                    <XCircle className="w-3 h-3" />
                    Cerrar
                  </button>
                ) : (
                  <span
                    title="Proceso protegido (Windows / Anti-Cheat / Discord / OBS)"
                    className="px-2 py-1 rounded-lg bg-white/5 text-zinc-400 border border-white/10 text-[10px] flex items-center gap-1 shrink-0"
                  >
                    <Lock className="w-3 h-3 text-emerald-400" />
                    <Shield className="w-3 h-3 text-emerald-400 hidden sm:inline" />
                    Protegido
                  </span>
                )}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
});

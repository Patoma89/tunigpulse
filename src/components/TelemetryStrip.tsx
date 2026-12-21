import { memo } from "react";
import { Cpu, HardDrive, MemoryStick, Wifi } from "lucide-react";
import type { LiveTelemetry, SystemProfile } from "../types/system";

function formatRate(kbps: number): string {
  if (kbps >= 1024) return `${(kbps / 1024).toFixed(1)} MB/s`;
  return `${kbps.toFixed(0)} KB/s`;
}

interface TelemetryStripProps {
  telemetry: LiveTelemetry | null;
  cpuHistory: number[];
  profile: SystemProfile | null;
}

function Sparkline({ values }: { values: number[] }) {
  if (values.length < 2) {
    return <div className="h-8 w-full rounded bg-white/[0.02]" />;
  }
  const max = 100;
  const width = 160;
  const height = 32;
  const pts = values
    .map((v, idx) => {
      const x = (idx / (values.length - 1)) * width;
      const y = height - (Math.min(max, Math.max(0, v)) / max) * (height - 4) - 2;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");

  return (
    <svg viewBox={`0 0 ${width} ${height}`} className="w-full h-8 overflow-visible">
      <polyline
        fill="none"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
        strokeLinejoin="round"
        points={pts}
        className="text-cyan-400"
      />
    </svg>
  );
}

export const TelemetryStrip = memo(function TelemetryStrip({
  telemetry,
  cpuHistory,
  profile,
}: TelemetryStripProps) {
  const primaryDisk =
    profile?.disks.find((d) => d.mountPoints.some((m) => m.startsWith("C:"))) ??
    profile?.disks[0];

  return (
    <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-4">
      {/* CPU Card */}
      <div className="glass-panel rounded-2xl p-4 flex flex-col justify-between gap-2">
        <div className="flex items-center justify-between">
          <span className="text-xs font-medium text-zinc-400 flex items-center gap-1.5">
            <Cpu className="w-3.5 h-3.5 text-cyan-400" />
            Uso de CPU
          </span>
          <span className="text-xs px-2 py-0.5 rounded-full bg-cyan-500/10 text-cyan-300 border border-cyan-500/20">
            {profile ? `${profile.cpu.physicalCores}C / ${profile.cpu.logicalCores}T` : "..."}
          </span>
        </div>
        <div className="flex items-end justify-between gap-3">
          <div className="text-2xl font-bold text-white tabular-nums">
            {telemetry ? `${telemetry.cpuUsagePercent.toFixed(1)}%` : "—"}
          </div>
          <div className="flex-1 max-w-[140px]">
            <Sparkline values={cpuHistory} />
          </div>
        </div>
        <div className="text-[11px] text-zinc-500 truncate">
          {profile?.cpu.name ?? "Detectando procesador..."}
        </div>
      </div>

      {/* RAM Card */}
      <div className="glass-panel rounded-2xl p-4 flex flex-col justify-between gap-2">
        <div className="flex items-center justify-between">
          <span className="text-xs font-medium text-zinc-400 flex items-center gap-1.5">
            <MemoryStick className="w-3.5 h-3.5 text-emerald-400" />
            Memoria RAM
          </span>
          <span className="text-xs px-2 py-0.5 rounded-full bg-emerald-500/10 text-emerald-300 border border-emerald-500/20">
            {profile?.ram.configuredSpeedMhz
              ? `${profile.ram.configuredSpeedMhz} MT/s`
              : profile?.ram.memoryType ?? "RAM"}
          </span>
        </div>
        <div className="flex items-baseline justify-between">
          <span className="text-2xl font-bold text-white tabular-nums">
            {telemetry ? `${telemetry.ramUsedGb.toFixed(1)} GB` : "—"}
          </span>
          <span className="text-xs text-zinc-400 tabular-nums">
            {telemetry ? `/ ${telemetry.ramTotalGb.toFixed(0)} GB (${telemetry.ramUsagePercent.toFixed(0)}%)` : ""}
          </span>
        </div>
        <div className="h-1.5 rounded-full bg-zinc-800 overflow-hidden">
          <div
            className="h-full bg-emerald-400 rounded-full transition-all duration-300"
            style={{ width: `${telemetry?.ramUsagePercent ?? 0}%` }}
          />
        </div>
      </div>

      {/* Primary Disk Card */}
      <div className="glass-panel rounded-2xl p-4 flex flex-col justify-between gap-2">
        <div className="flex items-center justify-between">
          <span className="text-xs font-medium text-zinc-400 flex items-center gap-1.5">
            <HardDrive className="w-3.5 h-3.5 text-violet-400" />
            Disco Principal
          </span>
          <span
            className={`text-xs px-2 py-0.5 rounded-full border ${
              primaryDisk?.healthStatus === "Healthy"
                ? "bg-emerald-500/10 text-emerald-300 border-emerald-500/20"
                : "bg-amber-500/10 text-amber-300 border-amber-500/20"
            }`}
          >
            SMART: {primaryDisk?.healthStatus ?? "..."}
          </span>
        </div>
        <div className="flex items-baseline justify-between">
          <span className="text-2xl font-bold text-white tabular-nums">
            {primaryDisk ? `${primaryDisk.freeGb.toFixed(1)} GB` : "—"}
          </span>
          <span className="text-xs text-zinc-400">
            {primaryDisk ? `libres (${primaryDisk.freePercent.toFixed(1)}%)` : ""}
          </span>
        </div>
        <div className="text-[11px] text-zinc-500 truncate">
          {primaryDisk
            ? `${primaryDisk.model}${primaryDisk.temperatureC ? ` · ${primaryDisk.temperatureC}°C` : ""}`
            : "Leyendo almacenamiento..."}
        </div>
      </div>

      {/* Network & GPU Temp Card */}
      <div className="glass-panel rounded-2xl p-4 flex flex-col justify-between gap-2">
        <div className="flex items-center justify-between">
          <span className="text-xs font-medium text-zinc-400 flex items-center gap-1.5">
            <Wifi className="w-3.5 h-3.5 text-sky-400" />
            Red & GPU en vivo
          </span>
          {telemetry?.gpuTempC !== null && telemetry?.gpuTempC !== undefined ? (
            <span className="text-xs px-2 py-0.5 rounded-full bg-sky-500/10 text-sky-300 border border-sky-500/20">
              GPU {telemetry.gpuTempC}°C ({telemetry.gpuUsagePercent ?? 0}%)
            </span>
          ) : (
            <span className="text-xs px-2 py-0.5 rounded-full bg-white/5 text-zinc-400 border border-white/10">
              Red Activa
            </span>
          )}
        </div>
        <div className="flex items-center justify-between text-sm font-semibold tabular-nums">
          <div>
            <span className="text-[11px] text-zinc-500 block font-normal">Bajada</span>
            <span className="text-white">{telemetry ? formatRate(telemetry.netRxKbps) : "—"}</span>
          </div>
          <div className="text-right">
            <span className="text-[11px] text-zinc-500 block font-normal">Subida</span>
            <span className="text-cyan-300">{telemetry ? formatRate(telemetry.netTxKbps) : "—"}</span>
          </div>
        </div>
        <div className="text-[11px] text-zinc-500 truncate">
          {telemetry?.topProcesses[0]
            ? `Top proc: ${telemetry.topProcesses[0].name} (${telemetry.topProcesses[0].cpuPercent.toFixed(1)}%)`
            : "Midiendo procesos..."}
        </div>
      </div>
    </div>
  );
});

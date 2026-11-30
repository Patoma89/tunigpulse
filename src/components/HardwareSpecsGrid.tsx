import { Cpu, HardDrive, MemoryStick, Monitor, ShieldAlert, Zap } from "lucide-react";
import type { SystemProfile } from "../types/system";

interface HardwareSpecsGridProps {
  profile: SystemProfile;
}

const ARCH_LABELS: Record<string, string> = {
  amdRyzenX3DDualCcd: "Ryzen X3D Dual-CCD (Core Parking)",
  amdRyzenX3D: "Ryzen 3D V-Cache",
  amdRyzenModern: "Ryzen CPPC2 / Precision Boost 2",
  intelHybrid: "Intel Híbrido (Thread Director)",
  standard: "Arquitectura Estándar",
};

export function HardwareSpecsGrid({ profile }: HardwareSpecsGridProps) {
  return (
    <section className="grid grid-cols-1 lg:grid-cols-2 gap-4">
      {/* CPU & Power */}
      <div className="glass-panel rounded-2xl p-5 space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold text-white flex items-center gap-2">
            <Cpu className="w-4 h-4 text-cyan-400" />
            Procesador & Energía
          </h3>
          <span className="text-[11px] px-2.5 py-0.5 rounded-full bg-cyan-500/10 text-cyan-300 border border-cyan-500/20">
            {ARCH_LABELS[profile.cpu.archClass] ?? profile.cpu.archClass}
          </span>
        </div>
        <p className="text-base font-bold text-white">{profile.cpu.name}</p>
        <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5 text-xs">
          <div className="rounded-xl bg-white/[0.03] p-2.5 border border-white/5">
            <span className="text-zinc-500 block">Núcleos / Hilos</span>
            <span className="text-zinc-100 font-semibold">
              {profile.cpu.physicalCores}C / {profile.cpu.logicalCores}T
            </span>
          </div>
          <div className="rounded-xl bg-white/[0.03] p-2.5 border border-white/5">
            <span className="text-zinc-500 block">Plan de Energía</span>
            <span className="text-zinc-100 font-semibold truncate block">
              {profile.powerAndGaming.activePlanName}
            </span>
          </div>
          <div className="rounded-xl bg-white/[0.03] p-2.5 border border-white/5">
            <span className="text-zinc-500 block">Apps al Inicio</span>
            <span className="text-zinc-100 font-semibold">
              {profile.powerAndGaming.startupAppCount} detectadas
            </span>
          </div>
        </div>
        {profile.cpu.vendor === "amd" && (
          <div className="flex flex-wrap gap-2 pt-1 text-[11px]">
            <span
              className={`px-2 py-0.5 rounded-md border ${
                profile.cpu.amdChipsetDriverOk
                  ? "bg-emerald-500/10 text-emerald-300 border-emerald-500/20"
                  : "bg-amber-500/10 text-amber-300 border-amber-500/20"
              }`}
            >
              AMD Chipset: {profile.cpu.amdChipsetDriverOk ? "OK" : "Verificar"}
            </span>
            {profile.cpu.archClass === "amdRyzenX3DDualCcd" && (
              <span
                className={`px-2 py-0.5 rounded-md border ${
                  profile.cpu.amd3dvcacheServiceRunning
                    ? "bg-emerald-500/10 text-emerald-300 border-emerald-500/20"
                    : "bg-rose-500/10 text-rose-300 border-rose-500/20"
                }`}
              >
                3D V-Cache Svc:{" "}
                {profile.cpu.amd3dvcacheServiceRunning ? "Activo" : "Detenido"}
              </span>
            )}
          </div>
        )}
      </div>

      {/* GPU & Monitors */}
      <div className="glass-panel rounded-2xl p-5 space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold text-white flex items-center gap-2">
            <Monitor className="w-4 h-4 text-emerald-400" />
            Gráficos & Monitores
          </h3>
          <span className="text-[11px] px-2.5 py-0.5 rounded-full bg-white/5 text-zinc-300 border border-white/10">
            HAGS:{" "}
            {profile.powerAndGaming.hagsEnabled === null
              ? "N/D"
              : profile.powerAndGaming.hagsEnabled
              ? "Activo"
              : "Apagado"}
          </span>
        </div>

        <div className="space-y-2">
          {profile.gpus.map((gpu, idx) => (
            <div
              key={`${gpu.name}-${idx}`}
              className="rounded-xl bg-white/[0.03] p-3 border border-white/5 flex items-center justify-between gap-3"
            >
              <div className="min-w-0">
                <p className="text-sm font-bold text-white truncate">{gpu.name}</p>
                <p className="text-[11px] text-zinc-400 mt-0.5">
                  Driver {gpu.driverVersion}
                  {gpu.driverDate ? ` (${gpu.driverDate})` : ""}
                </p>
              </div>
              <div className="text-right shrink-0">
                <span className="text-sm font-bold text-emerald-300">
                  {gpu.vramGb > 0 ? `${gpu.vramGb.toFixed(0)} GB VRAM` : "Integrada"}
                </span>
                {gpu.rebarEnabled !== null && (
                  <span className="block text-[11px] text-zinc-400">
                    ReBAR: {gpu.rebarEnabled ? "ON" : "OFF"}
                  </span>
                )}
              </div>
            </div>
          ))}
        </div>

        <div className="space-y-1.5 pt-1">
          {profile.monitors.map((mon, idx) => {
            const trapped =
              mon.maxSupportedHz >= 100 && mon.currentHz + 10 < mon.maxSupportedHz;
            return (
              <div
                key={`${mon.deviceName}-${idx}`}
                className="flex items-center justify-between text-xs px-3 py-2 rounded-lg bg-white/[0.02] border border-white/5"
              >
                <span className="text-zinc-200 truncate">
                  {mon.friendlyName}{" "}
                  {mon.isPrimary && (
                    <span className="text-[10px] text-cyan-400 ml-1">(Principal)</span>
                  )}
                </span>
                <span
                  className={`font-mono font-semibold shrink-0 ml-2 ${
                    trapped ? "text-rose-400" : "text-emerald-300"
                  }`}
                >
                  {mon.width}x{mon.height} @ {mon.currentHz}Hz / max {mon.maxSupportedHz}Hz
                </span>
              </div>
            );
          })}
        </div>
      </div>

      {/* RAM Slots Map */}
      <div className="glass-panel rounded-2xl p-5 space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold text-white flex items-center gap-2">
            <MemoryStick className="w-4 h-4 text-sky-400" />
            Memoria RAM ({profile.ram.totalGb.toFixed(0)} GB {profile.ram.memoryType})
          </h3>
          <span
            className={`text-[11px] px-2.5 py-0.5 rounded-full border ${
              profile.ram.suspectedWrongSlots || profile.ram.suspectedNoXmp
                ? "bg-amber-500/10 text-amber-300 border-amber-500/25"
                : "bg-emerald-500/10 text-emerald-300 border-emerald-500/20"
            }`}
          >
            {profile.ram.channelMode} · {profile.ram.configuredSpeedMhz} MT/s
          </span>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
          {profile.ram.modules.map((mod, idx) => (
            <div
              key={`${mod.deviceLocator}-${idx}`}
              className="rounded-xl bg-white/[0.03] p-3 border border-white/5 text-xs space-y-1"
            >
              <div className="flex items-center justify-between">
                <span className="font-mono text-cyan-300 font-semibold">
                  {mod.deviceLocator || mod.bankLabel || `Slot ${idx + 1}`}
                </span>
                <span className="text-white font-bold">
                  {mod.capacityGb.toFixed(0)} GB {mod.memoryType}
                </span>
              </div>
              <div className="text-zinc-400 truncate">
                {mod.manufacturer} · {mod.partNumber}
              </div>
              <div className="text-[11px] text-zinc-500">
                Activa: {mod.configuredSpeedMhz} MT/s (SPD: {mod.ratedSpeedMhz} MT/s)
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Storage & System Health */}
      <div className="glass-panel rounded-2xl p-5 space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-semibold text-white flex items-center gap-2">
            <HardDrive className="w-4 h-4 text-violet-400" />
            Almacenamiento & Diagnóstico BSOD
          </h3>
          <span className="text-[11px] text-zinc-400 flex items-center gap-1">
            <Zap className="w-3.5 h-3.5 text-amber-400" />
            Uptime: {profile.os.uptimeHours.toFixed(1)}h
          </span>
        </div>

        <div className="space-y-2.5">
          {profile.disks.map((disk, idx) => {
            const usedPct = Math.min(100, Math.max(0, 100 - disk.freePercent));
            return (
              <div
                key={`${disk.model}-${idx}`}
                className="rounded-xl bg-white/[0.03] p-3 border border-white/5 text-xs space-y-2"
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <p className="font-semibold text-white truncate">
                      {disk.model}{" "}
                      {disk.mountPoints.length > 0 && (
                        <span className="text-cyan-300 font-mono">
                          [{disk.mountPoints.join(", ")}]
                        </span>
                      )}
                    </p>
                    <p className="text-[11px] text-zinc-400">
                      {disk.mediaType} · {disk.busType} · Salud: {disk.healthStatus}
                      {disk.temperatureC ? ` · ${disk.temperatureC}°C` : ""}
                      {disk.wearPercent !== null ? ` · Desgaste: ${disk.wearPercent}%` : ""}
                    </p>
                  </div>
                  <span className="font-mono text-zinc-200 shrink-0">
                    {disk.freeGb.toFixed(0)}/{disk.totalGb.toFixed(0)} GB libres
                  </span>
                </div>
                <div className="h-1.5 rounded-full bg-zinc-800 overflow-hidden">
                  <div
                    className={`h-full rounded-full ${
                      disk.freePercent < 10
                        ? "bg-rose-400"
                        : disk.freePercent < 15
                        ? "bg-amber-400"
                        : "bg-violet-400"
                    }`}
                    style={{ width: `${usedPct}%` }}
                  />
                </div>
              </div>
            );
          })}
        </div>

        <div className="rounded-xl bg-white/[0.02] p-2.5 border border-white/5 flex items-center justify-between text-xs">
          <span className="text-zinc-400 flex items-center gap-1.5">
            <ShieldAlert className="w-3.5 h-3.5 text-zinc-400" />
            Minidumps (Pantallazos Azules):
          </span>
          <span className="text-zinc-200 font-medium">
            {profile.os.minidumps.length === 0
              ? "0 recientes (limpio)"
              : `${profile.os.minidumps.length} recientes (último: ${profile.os.minidumps[0].modifiedAt})`}
          </span>
        </div>
      </div>
    </section>
  );
}

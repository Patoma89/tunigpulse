import {
  CircuitBoard,
  Cpu,
  HardDrive,
  MemoryStick,
  Monitor,
  ShieldCheck,
  Volume2,
} from "lucide-react";
import type { SystemProfile } from "../types/system";

interface HardwareProViewProps {
  profile: SystemProfile | null;
  isAdmin?: boolean;
}

const ARCH_LABELS: Record<string, string> = {
  amdRyzenX3DDualCcd: "Ryzen X3D Dual-CCD (Core Parking)",
  amdRyzenX3D: "Ryzen 3D V-Cache",
  amdRyzenModern: "Ryzen CPPC2 / Precision Boost 2",
  intelHybrid: "Intel Híbrido (Thread Director)",
  standard: "Arquitectura Estándar",
};

function formatCache(kb: number): string {
  if (!kb) return "N/D";
  if (kb >= 1024) return `${(kb / 1024).toFixed(0)} MB`;
  return `${kb} KB`;
}

export function HardwareProView({ profile, isAdmin = false }: HardwareProViewProps) {
  if (!profile) {
    return (
      <div className="glass-panel rounded-2xl p-8 text-sm text-zinc-400">
        Cargando inventario completo de hardware...
      </div>
    );
  }

  const gpu = profile.gpus[0];
  const emptySlotsCount = Math.max(0, profile.ram.totalSlots - profile.ram.modules.length);

  return (
    <div className="space-y-6">
      {/* Pro Hero Summary Strip */}
      <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-3">
        <div className="glass-panel rounded-2xl p-4 space-y-1">
          <span className="text-[11px] text-cyan-300 font-semibold uppercase tracking-wider">
            Procesador
          </span>
          <p className="text-sm font-bold text-white truncate">{profile.cpu.name}</p>
          <p className="text-[11px] text-zinc-400">
            {profile.cpu.physicalCores}C / {profile.cpu.logicalCores}T · Socket{" "}
            {profile.cpu.socket}
          </p>
        </div>
        <div className="glass-panel rounded-2xl p-4 space-y-1">
          <span className="text-[11px] text-emerald-300 font-semibold uppercase tracking-wider">
            Placa de Video
          </span>
          <p className="text-sm font-bold text-white truncate">
            {gpu ? gpu.name : "Gráficos Integrados"}
          </p>
          <p className="text-[11px] text-zinc-400">
            {gpu && gpu.vramGb > 0 ? `${gpu.vramGb.toFixed(0)} GB VRAM · ` : ""}
            Driver {gpu?.driverVersion ?? "N/D"}
          </p>
        </div>
        <div className="glass-panel rounded-2xl p-4 space-y-1">
          <span className="text-[11px] text-sky-300 font-semibold uppercase tracking-wider">
            Motherboard & BIOS
          </span>
          <p className="text-sm font-bold text-white truncate">
            {profile.motherboard.manufacturer} {profile.motherboard.product}
          </p>
          <p className="text-[11px] text-zinc-400">
            BIOS {profile.motherboard.biosVersion}{" "}
            {profile.motherboard.biosDate ? `(${profile.motherboard.biosDate})` : ""}
          </p>
        </div>
        <div className="glass-panel rounded-2xl p-4 space-y-1">
          <span className="text-[11px] text-violet-300 font-semibold uppercase tracking-wider">
            Memoria & Plataforma
          </span>
          <p className="text-sm font-bold text-white truncate">
            {profile.ram.totalGb.toFixed(0)} GB {profile.ram.memoryType} @{" "}
            {profile.ram.configuredSpeedMhz} MT/s
          </p>
          <p className="text-[11px] text-zinc-400">
            {profile.ram.channelMode} · {profile.ram.moduleCount}/{profile.ram.totalSlots} slots
          </p>
        </div>
      </div>

      {/* Main Grid: CPU + Motherboard */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* CPU Detail */}
        <section className="glass-panel rounded-2xl p-5 space-y-4">
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-sm font-bold text-white flex items-center gap-2">
              <Cpu className="w-4 h-4 text-cyan-400" />
              Procesador (Especificaciones)
            </h3>
            <span className="text-[11px] px-2.5 py-0.5 rounded-full bg-cyan-500/10 text-cyan-300 border border-cyan-500/20">
              {ARCH_LABELS[profile.cpu.archClass] ?? profile.cpu.archClass}
            </span>
          </div>

          <p className="text-base font-bold text-white">{profile.cpu.name}</p>

          <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5 text-xs">
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Núcleos / Hilos</span>
              <span className="text-white font-semibold">
                {profile.cpu.physicalCores}C / {profile.cpu.logicalCores}T
              </span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Reloj Base</span>
              <span className="text-white font-semibold">
                {profile.cpu.baseClockMhz > 0 ? `${profile.cpu.baseClockMhz} MHz` : "N/D"}
              </span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Socket</span>
              <span className="text-white font-semibold">{profile.cpu.socket}</span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Caché L2</span>
              <span className="text-white font-semibold">{formatCache(profile.cpu.l2CacheKb)}</span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Caché L3</span>
              <span className="text-white font-semibold">{formatCache(profile.cpu.l3CacheKb)}</span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Virtualización BIOS</span>
              <span className="text-white font-semibold">
                {profile.cpu.virtualizationEnabled === null
                  ? "N/D"
                  : profile.cpu.virtualizationEnabled
                  ? "Activada"
                  : "Desactivada"}
              </span>
            </div>
          </div>

          {profile.cpu.vendor === "amd" && (
            <div className="flex flex-wrap gap-2 text-[11px]">
              <span
                className={`px-2.5 py-1 rounded-lg border ${
                  profile.cpu.amdChipsetDriverOk
                    ? "bg-emerald-500/10 text-emerald-300 border-emerald-500/20"
                    : "bg-amber-500/10 text-amber-300 border-amber-500/20"
                }`}
              >
                Driver Chipset AMD: {profile.cpu.amdChipsetDriverOk ? "Detectado" : "Verificar"}
              </span>
              {profile.cpu.archClass === "amdRyzenX3DDualCcd" && (
                <span
                  className={`px-2.5 py-1 rounded-lg border ${
                    profile.cpu.amd3dvcacheServiceRunning
                      ? "bg-emerald-500/10 text-emerald-300 border-emerald-500/20"
                      : "bg-rose-500/10 text-rose-300 border-rose-500/20"
                  }`}
                >
                  3D V-Cache Svc: {profile.cpu.amd3dvcacheServiceRunning ? "Activo" : "Detenido"}
                </span>
              )}
            </div>
          )}
        </section>

        {/* Motherboard, BIOS & Platform Security */}
        <section className="glass-panel rounded-2xl p-5 space-y-4">
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-sm font-bold text-white flex items-center gap-2">
              <CircuitBoard className="w-4 h-4 text-emerald-400" />
              Motherboard, BIOS & Seguridad
            </h3>
            <span className="text-[11px] px-2.5 py-0.5 rounded-full bg-white/5 text-zinc-300 border border-white/10">
              {profile.os.chassis === "laptop" ? "Notebook" : "Desktop"}
            </span>
          </div>

          <p className="text-base font-bold text-white">
            {profile.motherboard.manufacturer} {profile.motherboard.product}
          </p>

          <div className="grid grid-cols-2 sm:grid-cols-3 gap-2.5 text-xs">
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">BIOS Vendor</span>
              <span className="text-white font-semibold truncate block">
                {profile.motherboard.biosVendor}
              </span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Versión BIOS</span>
              <span className="text-white font-semibold">
                {profile.motherboard.biosVersion}
              </span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Fecha BIOS</span>
              <span className="text-white font-semibold">
                {profile.motherboard.biosDate || "N/D"}
              </span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Secure Boot</span>
              <span
                className={`font-semibold ${
                  profile.motherboard.secureBootEnabled ? "text-emerald-300" : "text-amber-300"
                }`}
              >
                {profile.motherboard.secureBootEnabled === null
                  ? "Legacy / N/D"
                  : profile.motherboard.secureBootEnabled
                  ? "Activo"
                  : "Apagado"}
              </span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Módulo TPM</span>
              <span
                className={`font-semibold ${
                  profile.motherboard.tpmPresent ? "text-emerald-300" : "text-amber-300"
                }`}
              >
                {profile.motherboard.tpmPresent === null
                  ? "N/D"
                  : profile.motherboard.tpmPresent
                  ? "Presente (2.0)"
                  : "No detectado"}
              </span>
            </div>
            <div className="rounded-xl bg-white/[0.03] p-3 border border-white/6">
              <span className="text-zinc-500 block">Aislamiento VBS</span>
              <span className="text-white font-semibold">
                {profile.powerAndGaming.vbsEnabled === null
                  ? "N/D"
                  : profile.powerAndGaming.vbsEnabled
                  ? "Activo"
                  : "Apagado"}
              </span>
            </div>
          </div>
        </section>
      </div>

      {/* RAM Visual Slots Map */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h3 className="text-sm font-bold text-white flex items-center gap-2">
            <MemoryStick className="w-4 h-4 text-sky-400" />
            Mapa de Memoria RAM ({profile.ram.totalGb.toFixed(0)} GB {profile.ram.memoryType})
          </h3>
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <span className="px-2.5 py-1 rounded-lg bg-cyan-500/10 text-cyan-300 border border-cyan-500/20 font-semibold">
              {profile.ram.channelMode}
            </span>
            <span className="px-2.5 py-1 rounded-lg bg-white/5 text-zinc-200 border border-white/10 font-mono">
              Activa: {profile.ram.configuredSpeedMhz} MT/s (SPD: {profile.ram.ratedSpeedMhz} MT/s)
            </span>
          </div>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
          {profile.ram.modules.map((mod, idx) => (
            <div
              key={`${mod.deviceLocator}-${idx}`}
              className="rounded-xl bg-cyan-500/[0.05] border border-cyan-500/25 p-3.5 text-xs space-y-1.5"
            >
              <div className="flex items-center justify-between gap-2">
                <div className="min-w-0">
                  <span className="font-mono text-cyan-300 font-bold block truncate">
                    {mod.deviceLocator || mod.bankLabel || `DIMM ${idx + 1}`}
                  </span>
                  {mod.bankLabel &&
                    mod.deviceLocator &&
                    mod.bankLabel.toLowerCase() !== mod.deviceLocator.toLowerCase() && (
                      <span className="text-[10px] font-mono text-zinc-400 block truncate">
                        {mod.bankLabel}
                      </span>
                    )}
                </div>
                <span className="text-white font-bold shrink-0">
                  {mod.capacityGb.toFixed(0)} GB {mod.memoryType}
                </span>
              </div>
              <p className="text-zinc-300 truncate font-medium">
                {mod.manufacturer} · {mod.partNumber}
              </p>
              <div className="flex items-center justify-between text-[11px] text-zinc-400 pt-1 border-t border-white/5">
                <span>{mod.configuredSpeedMhz} MT/s</span>
                <span>
                  {mod.voltageMv ? `${(mod.voltageMv / 1000).toFixed(2)}V` : "Voltaje auto"}
                </span>
              </div>
            </div>
          ))}

          {Array.from({ length: emptySlotsCount }).map((_, idx) => (
            <div
              key={`empty-${idx}`}
              className="rounded-xl border border-dashed border-white/12 bg-white/[0.01] p-3.5 text-xs flex flex-col justify-center items-center text-zinc-500 min-h-[88px]"
            >
              <span className="font-mono">Slot Libre</span>
              <span className="text-[11px]">Disponible para expansión</span>
            </div>
          ))}
        </div>
      </section>

      {/* GPU, Monitors & Storage */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        <section className="glass-panel rounded-2xl p-5 space-y-4">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-bold text-white flex items-center gap-2">
              <Monitor className="w-4 h-4 text-emerald-400" />
              GPUs & Pantallas
            </h3>
            <span className="text-[11px] px-2.5 py-0.5 rounded-full bg-white/5 text-zinc-300 border border-white/10">
              HAGS:{" "}
              {profile.powerAndGaming.hagsEnabled === null
                ? "N/D"
                : profile.powerAndGaming.hagsEnabled
                ? "ON"
                : "OFF"}
            </span>
          </div>

          <div className="space-y-2.5">
            {profile.gpus.map((g, idx) => (
              <div
                key={`${g.name}-${idx}`}
                className="rounded-xl bg-white/[0.03] border border-white/6 p-3.5 text-xs space-y-1"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="font-bold text-white text-sm truncate">{g.name}</span>
                  <span className="text-emerald-300 font-bold shrink-0">
                    {g.vramGb > 0 ? `${g.vramGb.toFixed(0)} GB VRAM` : "Integrada"}
                  </span>
                </div>
                <p className="text-zinc-400">
                  Driver {g.driverVersion}
                  {g.driverDate ? ` (${g.driverDate})` : ""} · ReBAR:{" "}
                  {g.rebarEnabled === null ? "N/D" : g.rebarEnabled ? "ON" : "OFF"}
                </p>
                {g.pcieLinkInfo && (
                  <p className="text-[11px] text-zinc-500 font-mono truncate">{g.pcieLinkInfo}</p>
                )}
              </div>
            ))}
          </div>

          <div className="space-y-2 pt-1">
            {profile.monitors.map((mon, idx) => {
              const trapped =
                mon.maxSupportedHz >= 100 && mon.currentHz + 10 < mon.maxSupportedHz;
              return (
                <div
                  key={`${mon.deviceName}-${idx}`}
                  className="rounded-xl bg-white/[0.02] border border-white/6 px-3.5 py-2.5 flex items-center justify-between text-xs"
                >
                  <span className="text-zinc-200 truncate">
                    {mon.friendlyName}
                    {mon.isPrimary && <span className="text-cyan-400 ml-1.5">(Principal)</span>}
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
        </section>

        {/* Storage & Audio */}
        <section className="glass-panel rounded-2xl p-5 space-y-4">
          <h3 className="text-sm font-bold text-white flex items-center gap-2">
            <HardDrive className="w-4 h-4 text-violet-400" />
            Almacenamiento SMART & Audio
          </h3>

          <div className="space-y-2.5">
            {profile.disks.map((disk, idx) => {
              const usedPct = Math.min(100, Math.max(0, 100 - disk.freePercent));
              const lifePct =
                disk.wearPercent !== null
                  ? Math.max(0, Math.min(100, 100 - disk.wearPercent))
                  : null;
              return (
                <div
                  key={`${disk.model}-${idx}`}
                  className="rounded-xl bg-white/[0.03] border border-white/6 p-3.5 text-xs space-y-2"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-bold text-white truncate">
                      {disk.model}{" "}
                      {disk.mountPoints.length > 0 && (
                        <span className="text-cyan-300 font-mono">
                          [{disk.mountPoints.join(", ")}]
                        </span>
                      )}
                    </span>
                    <span className="font-mono text-zinc-200 shrink-0">
                      {disk.freeGb.toFixed(0)}/{disk.totalGb.toFixed(0)} GB libres
                    </span>
                  </div>
                  <div className="flex flex-wrap gap-2.5 text-[11px] text-zinc-300">
                    <span className="px-2 py-0.5 rounded bg-white/5 border border-white/8">
                      {disk.mediaType} · {disk.busType}
                    </span>
                    <span
                      className={`px-2 py-0.5 rounded border ${
                        disk.healthStatus === "Healthy"
                          ? "bg-emerald-500/10 text-emerald-300 border-emerald-500/20"
                          : "bg-amber-500/10 text-amber-300 border-amber-500/20"
                      }`}
                    >
                      SMART: {disk.healthStatus}
                    </span>
                    {lifePct !== null && (
                      <span
                        className={`px-2 py-0.5 rounded border font-mono ${
                          lifePct >= 80
                            ? "bg-emerald-500/10 text-emerald-300 border-emerald-500/20"
                            : lifePct >= 50
                            ? "bg-amber-500/10 text-amber-300 border-amber-500/20"
                            : "bg-rose-500/10 text-rose-300 border-rose-500/20"
                        }`}
                      >
                        Vida útil: {lifePct}% (Desgaste {disk.wearPercent}%)
                      </span>
                    )}
                    {disk.powerOnHours !== null && (
                      <span className="px-2 py-0.5 rounded bg-white/5 border border-white/8 font-mono text-zinc-300">
                        Uso: {disk.powerOnHours.toLocaleString()}h
                      </span>
                    )}
                    {disk.temperatureC !== null && (
                      <span className="px-2 py-0.5 rounded bg-white/5 border border-white/8 font-mono text-cyan-200">
                        Temp: {disk.temperatureC}°C
                        {disk.tempMaxC !== null ? ` (Máx ${disk.tempMaxC}°C)` : ""}
                      </span>
                    )}
                    {(disk.readErrors !== null || disk.writeErrors !== null) && (
                      <span className="px-2 py-0.5 rounded bg-white/5 border border-white/8 font-mono text-zinc-400">
                        Errores R/W: {disk.readErrors ?? 0} / {disk.writeErrors ?? 0}
                      </span>
                    )}
                  </div>
                  {!disk.smartAvailable && !isAdmin && (
                    <p className="text-[11px] text-amber-300/80">
                      Windows oculta desgaste S.M.A.R.T. y horas de uso en modo estándar. Ejecutá como Administrador para lectura completa.
                    </p>
                  )}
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

          {profile.audioDevices.length > 0 && (
            <div className="pt-2 border-t border-white/8 space-y-1.5">
              <span className="text-xs font-semibold text-zinc-300 flex items-center gap-1.5">
                <Volume2 className="w-3.5 h-3.5 text-cyan-400" />
                Dispositivos de Audio ({profile.audioDevices.length})
              </span>
              <div className="flex flex-wrap gap-1.5">
                {profile.audioDevices.map((aud, i) => (
                  <span
                    key={`${aud.name}-${i}`}
                    className="text-[11px] px-2.5 py-1 rounded-lg bg-white/[0.03] border border-white/6 text-zinc-300"
                  >
                    {aud.name}
                  </span>
                ))}
              </div>
            </div>
          )}

          <div className="rounded-xl bg-white/[0.02] border border-white/6 p-3 flex items-center justify-between text-xs">
            <span className="text-zinc-400 flex items-center gap-1.5">
              <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
              Pagefile: {profile.powerAndGaming.pagefileLocations.join(", ") || "Automático"}
            </span>
            <span className="text-zinc-300 font-mono">
              Uptime {profile.os.uptimeHours.toFixed(1)}h
            </span>
          </div>
        </section>
      </div>
    </div>
  );
}

import { memo, useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import {
  Activity,
  ArrowDownToLine,
  CircuitBoard,
  Cpu,
  FlaskConical,
  Gamepad2,
  Gauge,
  PackageX,
  Palette,
  ShieldCheck,
  Sparkles,
  Stethoscope,
  Thermometer,
  Trash2,
  Wifi,
} from "lucide-react";
import { preloadModal, preloadTab } from "../lib/lazyViews";
import { getSkinById, SKINS, type SkinId } from "../lib/skins";
import type { NavTabId } from "../types/system";

interface SidebarProps {
  activeTab: NavTabId;
  onSelectTab: (tab: NavTabId) => void;
  healthScore: number | null;
  chassisLabel: string;
  isAdmin: boolean | null;
  skinId: SkinId;
  onChangeSkin: (id: SkinId) => void;
  onOpenUpdates: () => void;
  availableUpdateVersion?: string | null;
}

interface NavItem {
  id: NavTabId;
  label: string;
  icon: React.ComponentType<{ className?: string }>;
}

const NAV_ITEMS: NavItem[] = [
  { id: "dashboard", label: "Resumen & Diagnóstico", icon: Activity },
  { id: "hardware", label: "Mi Hardware", icon: CircuitBoard },
  { id: "prolab", label: "Laboratorio Pro & BIOS", icon: FlaskConical },
  { id: "thermals", label: "Temperaturas", icon: Thermometer },
  { id: "benchmark", label: "Benchmark Express", icon: Gauge },
  { id: "cleaner", label: "Limpieza & Espacio", icon: Trash2 },
  { id: "tweaks", label: "Optimización Smart", icon: Sparkles },
  { id: "gaming", label: "Modo Juego & Inicio", icon: Gamepad2 },
  { id: "network", label: "Red & Latencia", icon: Wifi },
  { id: "debloat", label: "Debloater Quirúrgico", icon: PackageX },
  { id: "maintenance", label: "Doctor & Drivers", icon: Stethoscope },
  { id: "security", label: "Centro de Seguridad", icon: ShieldCheck },
];

export const Sidebar = memo(function Sidebar({
  activeTab,
  onSelectTab,
  healthScore,
  chassisLabel,
  isAdmin,
  skinId,
  onChangeSkin,
  onOpenUpdates,
  availableUpdateVersion,
}: SidebarProps) {
  const currentSkin = getSkinById(skinId);
  const [appVersion, setAppVersion] = useState("2.0.3");

  useEffect(() => {
    void getVersion()
      .then((v) => setAppVersion(v))
      .catch(() => {});
  }, []);

  return (
    <aside className="w-64 shrink-0 h-screen overflow-y-auto border-r border-white/8 tp-sidebar-bg flex flex-col justify-between p-4">
      <div>
        <div className="flex items-center gap-3 px-2 py-2 mb-4">
          <div className="w-9 h-9 rounded-xl tp-logo-grad flex items-center justify-center shadow-lg">
            <Cpu className="w-5 h-5 text-slate-950 stroke-[2.2]" />
          </div>
          <div>
            <h1 className="font-bold text-base tracking-tight text-white leading-none">
              TunigPulse
            </h1>
            <p className="text-[11px] text-cyan-400/90 font-medium mt-1">
              Hardware-Aware Engine
            </p>
          </div>
        </div>

        <nav className="space-y-1">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = activeTab === item.id;
            return (
              <button
                key={item.id}
                onClick={() => onSelectTab(item.id)}
                onMouseEnter={() => preloadTab(item.id)}
                onFocus={() => preloadTab(item.id)}
                className={`w-full flex items-center justify-between px-3 py-2 rounded-xl text-[13px] font-medium transition-all cursor-pointer ${
                  isActive
                    ? "bg-cyan-500/15 text-cyan-300 border border-cyan-500/30 shadow-sm"
                    : "text-zinc-400 hover:text-zinc-100 hover:bg-white/5 border border-transparent"
                }`}
              >
                <span className="flex items-center gap-2.5 truncate">
                  <Icon
                    className={`w-4 h-4 shrink-0 ${
                      isActive ? "text-cyan-400" : "text-zinc-500"
                    }`}
                  />
                  <span className="truncate">{item.label}</span>
                </span>
              </button>
            );
          })}
        </nav>
      </div>

      <div className="space-y-2.5 pt-4">
        {/* Skin Switcher */}
        <div className="rounded-xl border border-white/8 bg-white/[0.02] p-3 space-y-2">
          <div className="flex items-center justify-between text-[11px]">
            <span className="text-zinc-400 flex items-center gap-1.5 font-medium">
              <Palette className="w-3.5 h-3.5 text-cyan-400" />
              Skin
            </span>
            <span className="text-zinc-200 font-semibold">{currentSkin.name}</span>
          </div>
          <div className="flex items-center justify-between gap-1.5">
            {SKINS.map((s) => {
              const selected = s.id === skinId;
              return (
                <button
                  key={s.id}
                  onClick={() => onChangeSkin(s.id)}
                  title={s.name}
                  aria-label={`Skin ${s.name}`}
                  className={`flex-1 h-5 rounded-lg border transition-all cursor-pointer flex items-center justify-center ${
                    selected
                      ? "border-white scale-105 shadow-md"
                      : "border-white/10 opacity-75 hover:opacity-100"
                  }`}
                  style={{
                    background: `linear-gradient(135deg, ${s.swatchPrimary}, ${s.swatchSecondary})`,
                  }}
                >
                  {selected && <span className="w-1.5 h-1.5 rounded-full bg-slate-950" />}
                </button>
              );
            })}
          </div>
        </div>

        {/* Health & Update Box */}
        <div className="rounded-xl border border-white/8 bg-white/[0.02] p-3 space-y-2">
          <div className="flex items-center justify-between text-xs">
            <span className="text-zinc-400">Salud del sistema</span>
            <span
              className={`font-bold ${
                healthScore === null
                  ? "text-zinc-400"
                  : healthScore >= 85
                  ? "text-emerald-400"
                  : healthScore >= 65
                  ? "text-amber-400"
                  : "text-rose-400"
              }`}
            >
              {healthScore !== null ? `${healthScore}/100` : "..."}
            </span>
          </div>
          <div className="h-1.5 rounded-full bg-zinc-800 overflow-hidden">
            <div
              className={`h-full transition-all duration-500 rounded-full ${
                healthScore === null
                  ? "bg-zinc-600 w-0"
                  : healthScore >= 85
                  ? "bg-emerald-400"
                  : healthScore >= 65
                  ? "bg-amber-400"
                  : "bg-rose-400"
              }`}
              style={{ width: `${healthScore ?? 0}%` }}
            />
          </div>
          <div className="flex items-center justify-between text-[11px] text-zinc-500 pt-0.5">
            <span>{chassisLabel}</span>
            <span className="flex items-center gap-1.5">
              {isAdmin !== null && (
                <span
                  className={`px-1.5 py-0.5 rounded text-[10px] font-semibold ${
                    isAdmin
                      ? "bg-emerald-500/15 text-emerald-300"
                      : "bg-amber-500/15 text-amber-300"
                  }`}
                >
                  {isAdmin ? "Admin" : "Estándar"}
                </span>
              )}
              <span className="text-cyan-400/80">v{appVersion}</span>
            </span>
          </div>
          <button
            onClick={onOpenUpdates}
            onMouseEnter={() => preloadModal("update")}
            onFocus={() => preloadModal("update")}
            className={`w-full py-1.5 px-2.5 rounded-lg text-[11px] font-medium flex items-center justify-center gap-1.5 transition-colors cursor-pointer border ${
              availableUpdateVersion
                ? "bg-cyan-500/20 hover:bg-cyan-500/30 text-cyan-200 border-cyan-400/40 shadow-sm"
                : "bg-white/5 hover:bg-cyan-500/15 text-zinc-300 hover:text-cyan-200 border-white/8 hover:border-cyan-500/30"
            }`}
          >
            {availableUpdateVersion && (
              <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse shrink-0" />
            )}
            <ArrowDownToLine className="w-3.5 h-3.5 text-cyan-400 shrink-0" />
            {availableUpdateVersion
              ? `¡v${availableUpdateVersion} disponible!`
              : "Buscar actualización"}
          </button>
        </div>
      </div>
    </aside>
  );
});

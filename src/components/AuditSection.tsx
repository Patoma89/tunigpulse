import { memo, useMemo, useState } from "react";
import {
  AlertOctagon,
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  ExternalLink,
  Info,
} from "lucide-react";
import type { AuditFinding, AuditSeverity, NavTabId } from "../types/system";
import { openDisplaySettings, openPowerSettings } from "../lib/tauri";

interface AuditSectionProps {
  findings: AuditFinding[];
  healthScore: number;
  onNavigateTab?: (tab: NavTabId) => void;
}

const SEVERITY_META: Record<
  AuditSeverity,
  {
    label: string;
    badgeClass: string;
    borderClass: string;
    Icon: React.ComponentType<{ className?: string }>;
  }
> = {
  critical: {
    label: "Crítico",
    badgeClass: "bg-rose-500/15 text-rose-300 border-rose-500/30",
    borderClass: "border-rose-500/25",
    Icon: AlertOctagon,
  },
  warning: {
    label: "Aviso",
    badgeClass: "bg-amber-500/15 text-amber-300 border-amber-500/30",
    borderClass: "border-amber-500/25",
    Icon: AlertTriangle,
  },
  info: {
    label: "Info",
    badgeClass: "bg-sky-500/15 text-sky-300 border-sky-500/30",
    borderClass: "border-sky-500/20",
    Icon: Info,
  },
  optimal: {
    label: "Óptimo",
    badgeClass: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
    borderClass: "border-white/8",
    Icon: CheckCircle2,
  },
};

export const AuditSection = memo(function AuditSection({
  findings,
  healthScore,
  onNavigateTab,
}: AuditSectionProps) {
  const [filter, setFilter] = useState<"all" | AuditSeverity>("all");
  const [expandedIds, setExpandedIds] = useState<Record<string, boolean>>({});

  const { counts, visible } = useMemo(() => {
    const nextCounts = {
      all: findings.length,
      critical: 0,
      warning: 0,
      optimal: 0,
      info: 0,
    };
    const nextVisible: AuditFinding[] = [];
    for (const f of findings) {
      nextCounts[f.severity] += 1;
      if (filter === "all" || f.severity === filter) {
        nextVisible.push(f);
      }
    }
    return { counts: nextCounts, visible: nextVisible };
  }, [findings, filter]);

  const toggleExpand = (id: string) => {
    setExpandedIds((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const handleAction = async (actionKind: string | null) => {
    if (actionKind === "open_display_settings") {
      await openDisplaySettings();
    } else if (actionKind === "open_power_settings") {
      await openPowerSettings();
    } else if (actionKind === "goto_tweaks") {
      onNavigateTab?.("tweaks");
    } else if (actionKind === "goto_cleaner") {
      onNavigateTab?.("cleaner");
    }
  };

  return (
    <section className="glass-panel rounded-2xl p-5 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-base font-semibold text-white">
            Auditoría Inteligente de Hardware & Windows
          </h2>
          <p className="text-xs text-zinc-400 mt-0.5">
            Reglas adaptadas a tu CPU, RAM, discos y monitores. Puntaje actual:{" "}
            <span className="text-cyan-300 font-semibold">{healthScore}/100</span>
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {(
            [
              ["all", `Todos (${counts.all})`],
              ["critical", `Críticos (${counts.critical})`],
              ["warning", `Avisos (${counts.warning})`],
              ["info", `Info (${counts.info})`],
              ["optimal", `Óptimos (${counts.optimal})`],
            ] as const
          ).map(([key, label]) => (
            <button
              key={key}
              onClick={() => setFilter(key)}
              className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-colors cursor-pointer ${
                filter === key
                  ? "bg-cyan-500/20 text-cyan-200 border border-cyan-500/35"
                  : "bg-white/5 text-zinc-400 hover:text-zinc-200 border border-white/5"
              }`}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      <div className="space-y-2.5">
        {visible.length === 0 ? (
          <div className="text-sm text-zinc-400 py-6 text-center border border-dashed border-white/10 rounded-xl">
            No hay hallazgos en esta categoría.
          </div>
        ) : (
          visible.map((finding) => {
            const meta = SEVERITY_META[finding.severity];
            const Icon = meta.Icon;
            const expanded = !!expandedIds[finding.id];

            return (
              <div
                key={finding.id}
                className={`rounded-xl bg-[#0d1119]/80 border ${meta.borderClass} p-4 transition-colors`}
              >
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-start gap-3 min-w-0">
                    <div className={`p-2 rounded-lg border shrink-0 mt-0.5 ${meta.badgeClass}`}>
                      <Icon className="w-4 h-4" />
                    </div>
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <span
                          className={`text-[10px] uppercase tracking-wider font-semibold px-2 py-0.5 rounded-md border ${meta.badgeClass}`}
                        >
                          {meta.label}
                        </span>
                        <span className="text-[11px] text-zinc-500 font-medium">
                          {finding.category}
                        </span>
                      </div>
                      <h3 className="text-sm font-semibold text-white mt-1.5">
                        {finding.title}
                      </h3>
                      <p className="text-xs text-zinc-300 mt-1 leading-relaxed">
                        {finding.summary}
                      </p>
                    </div>
                  </div>

                  <div className="flex items-center gap-2 shrink-0">
                    {finding.actionKind && (
                      <button
                        onClick={() => handleAction(finding.actionKind)}
                        className="px-3 py-1.5 rounded-lg bg-cyan-500 hover:bg-cyan-400 text-slate-950 font-semibold text-xs flex items-center gap-1.5 transition-colors cursor-pointer"
                      >
                        {finding.actionKind === "goto_tweaks"
                          ? "Ir a Optimización"
                          : finding.actionKind === "goto_cleaner"
                          ? "Ir a Limpieza"
                          : "Abrir Ajuste"}
                        {finding.actionKind.startsWith("goto_") ? (
                          <ArrowRight className="w-3.5 h-3.5" />
                        ) : (
                          <ExternalLink className="w-3.5 h-3.5" />
                        )}
                      </button>
                    )}
                    <button
                      onClick={() => toggleExpand(finding.id)}
                      className="px-2.5 py-1.5 rounded-lg bg-white/5 hover:bg-white/10 text-zinc-300 text-xs flex items-center gap-1 border border-white/8 cursor-pointer"
                    >
                      Detalle
                      {expanded ? (
                        <ChevronUp className="w-3.5 h-3.5" />
                      ) : (
                        <ChevronDown className="w-3.5 h-3.5" />
                      )}
                    </button>
                  </div>
                </div>

                {expanded && (
                  <div className="mt-3 pt-3 border-t border-white/8 grid grid-cols-1 md:grid-cols-3 gap-3 text-xs">
                    <div className="rounded-lg bg-white/[0.02] p-2.5 border border-white/5">
                      <span className="text-zinc-500 block font-medium mb-1">
                        Por qué importa en tu hardware
                      </span>
                      <p className="text-zinc-300 leading-relaxed">{finding.whyItMatters}</p>
                    </div>
                    <div className="rounded-lg bg-white/[0.02] p-2.5 border border-white/5">
                      <span className="text-zinc-500 block font-medium mb-1">
                        Contexto detectado
                      </span>
                      <p className="text-cyan-200/90 font-mono text-[11px] break-words">
                        {finding.hardwareContext}
                      </p>
                    </div>
                    <div className="rounded-lg bg-white/[0.02] p-2.5 border border-white/5">
                      <span className="text-zinc-500 block font-medium mb-1">
                        Acción recomendada
                      </span>
                      <p className="text-emerald-300 leading-relaxed">
                        {finding.recommendedAction}
                      </p>
                    </div>
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>
    </section>
  );
});

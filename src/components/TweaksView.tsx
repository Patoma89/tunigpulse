import { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Cpu,
  Loader2,
  Lock,
  RotateCcw,
  Sparkles,
} from "lucide-react";
import { applyTweak, getTweaks, revertRollbackEntry } from "../lib/tauri";
import type { SystemProfile, TweakApplicability, TweakItem } from "../types/system";

interface TweaksViewProps {
  profile: SystemProfile | null;
  onAfterChange?: () => void;
}

const APP_BADGE: Record<
  TweakApplicability,
  { label: string; className: string }
> = {
  recommended: {
    label: "Recomendado para tu hardware",
    className: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
  },
  optional: {
    label: "Opcional",
    className: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  },
  notRecommended: {
    label: "No recomendado en tu CPU",
    className: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  },
  blocked: {
    label: "Bloqueado en Notebook",
    className: "bg-rose-500/15 text-rose-300 border-rose-500/30",
  },
};

export function TweaksView({ profile, onAfterChange }: TweaksViewProps) {
  const [tweaks, setTweaks] = useState<TweakItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<{ ok: boolean; msg: string } | null>(null);
  const [cardFeedback, setCardFeedback] = useState<Record<string, { ok: boolean; msg: string }>>({});

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const list = await getTweaks();
      setTweaks(list);
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const handleToggle = async (tweak: TweakItem) => {
    if (tweak.applicability === "blocked" || busyId) return;
    setBusyId(tweak.id);
    setFeedback(null);
    setCardFeedback((prev) => {
      const next = { ...prev };
      delete next[tweak.id];
      return next;
    });
    try {
      const res = await applyTweak(tweak.id, !tweak.isApplied);
      const fb = { ok: true, msg: res.message };
      setFeedback(fb);
      setCardFeedback((prev) => ({ ...prev, [tweak.id]: fb }));
      await load();
      onAfterChange?.();
    } catch (err) {
      const fb = { ok: false, msg: String(err) };
      setFeedback(fb);
      setCardFeedback((prev) => ({ ...prev, [tweak.id]: fb }));
    } finally {
      setBusyId(null);
    }
  };

  const handleRevert = async (tweakId: string) => {
    if (busyId) return;
    setBusyId(tweakId);
    setFeedback(null);
    setCardFeedback((prev) => {
      const next = { ...prev };
      delete next[tweakId];
      return next;
    });
    try {
      const msg = await revertRollbackEntry(tweakId);
      const fb = { ok: true, msg };
      setFeedback(fb);
      setCardFeedback((prev) => ({ ...prev, [tweakId]: fb }));
      await load();
      onAfterChange?.();
    } catch (err) {
      const fb = { ok: false, msg: String(err) };
      setFeedback(fb);
      setCardFeedback((prev) => ({ ...prev, [tweakId]: fb }));
    } finally {
      setBusyId(null);
    }
  };

  const categories = Array.from(new Set(tweaks.map((t) => t.category)));

  return (
    <div className="space-y-6">
      {/* Hardware Context Banner */}
      <div className="glass-panel rounded-2xl p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-start gap-3">
          <div className="p-2.5 rounded-xl bg-cyan-500/15 border border-cyan-500/25">
            <Cpu className="w-5 h-5 text-cyan-400" />
          </div>
          <div>
            <h3 className="text-sm font-bold text-white">
              Motor Hardware-Aware Activo
            </h3>
            <p className="text-xs text-zinc-300 mt-0.5">
              {profile
                ? `${profile.cpu.name} · Formato: ${
                    profile.os.chassis === "laptop" ? "Notebook (Guardia Térmica)" : "PC de Escritorio"
                  }`
                : "Cargando perfil de hardware..."}
            </p>
            <p className="text-[11px] text-zinc-400 mt-1">
              Cada cambio guarda automáticamente su valor original en <code className="text-cyan-300">journal.json</code> para poder revertirse en 1 clic.
            </p>
          </div>
        </div>
        <span className="text-xs px-3 py-1.5 rounded-xl bg-emerald-500/10 text-emerald-300 border border-emerald-500/25 font-medium">
          100% Reversible
        </span>
      </div>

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

      {loading && tweaks.length === 0 ? (
        <div className="glass-panel rounded-2xl p-10 flex items-center justify-center gap-2 text-sm text-zinc-400">
          <Loader2 className="w-4 h-4 animate-spin text-cyan-400" />
          Evaluando estado actual de Windows...
        </div>
      ) : (
        categories.map((cat) => (
          <section key={cat} className="space-y-3">
            <h3 className="text-sm font-semibold text-zinc-300 flex items-center gap-2 px-1">
              <Sparkles className="w-4 h-4 text-cyan-400" />
              {cat}
            </h3>

            <div className="grid grid-cols-1 gap-3">
              {tweaks
                .filter((t) => t.category === cat)
                .map((tweak) => {
                  const badge = APP_BADGE[tweak.applicability];
                  const blocked = tweak.applicability === "blocked";
                  const isBusy = busyId === tweak.id;

                  return (
                    <div
                      key={tweak.id}
                      className={`glass-panel rounded-2xl p-4 flex flex-wrap items-center justify-between gap-4 ${
                        blocked ? "opacity-70" : ""
                      }`}
                    >
                      <div className="space-y-1.5 max-w-2xl min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-sm font-bold text-white">
                            {tweak.name}
                          </span>
                          <span
                            className={`text-[10px] font-semibold px-2 py-0.5 rounded-md border ${badge.className}`}
                          >
                            {badge.label}
                          </span>
                          <span className="text-[10px] px-2 py-0.5 rounded-md bg-white/5 text-zinc-400 border border-white/10">
                            {tweak.impactLabel}
                          </span>
                          {tweak.extraMetric && (
                            <span className="text-[10px] px-2 py-0.5 rounded-md bg-cyan-500/15 text-cyan-300 border border-cyan-500/25 font-mono">
                              {tweak.extraMetric}
                            </span>
                          )}
                        </div>
                        <p className="text-xs text-zinc-300">{tweak.description}</p>
                        <p className="text-[11px] text-zinc-400">
                          {tweak.blockedReason ?? tweak.hardwareReason}
                        </p>
                      </div>

                      <div className="flex items-center gap-2.5 shrink-0">
                        {tweak.hasRollback && (
                          <button
                            disabled={isBusy}
                            onClick={() => void handleRevert(tweak.id)}
                            title="Restaurar valor original"
                            className="px-2.5 py-1.5 rounded-lg bg-white/5 hover:bg-white/10 text-zinc-300 text-xs border border-white/10 flex items-center gap-1 cursor-pointer"
                          >
                            <RotateCcw className="w-3.5 h-3.5" />
                            Restaurar
                          </button>
                        )}

                        {blocked ? (
                          <span className="px-3 py-1.5 rounded-xl bg-rose-500/10 border border-rose-500/25 text-rose-300 text-xs flex items-center gap-1.5">
                            <Lock className="w-3.5 h-3.5" />
                            Protegido
                          </span>
                        ) : (
                          <button
                            disabled={isBusy}
                            onClick={() => void handleToggle(tweak)}
                            className={`relative w-12 h-6 rounded-full transition-colors cursor-pointer flex items-center px-1 ${
                              tweak.isApplied ? "bg-emerald-500" : "bg-zinc-700"
                            }`}
                          >
                            {isBusy ? (
                              <Loader2 className="w-3.5 h-3.5 animate-spin text-white mx-auto" />
                            ) : (
                              <span
                                className={`w-4 h-4 rounded-full bg-white shadow transition-transform ${
                                  tweak.isApplied ? "translate-x-6" : "translate-x-0"
                                }`}
                              />
                            )}
                          </button>
                        )}
                      </div>

                      {cardFeedback[tweak.id] && (
                        <div
                          className={`w-full rounded-xl px-3 py-2 text-[11px] border flex items-center gap-2 ${
                            cardFeedback[tweak.id].ok
                              ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-200"
                              : "bg-rose-500/10 border-rose-500/30 text-rose-200"
                          }`}
                        >
                          {cardFeedback[tweak.id].ok ? (
                            <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                          ) : (
                            <AlertTriangle className="w-3.5 h-3.5 text-rose-400 shrink-0" />
                          )}
                          <span>{cardFeedback[tweak.id].msg}</span>
                        </div>
                      )}
                    </div>
                  );
                })}
            </div>
          </section>
        ))
      )}
    </div>
  );
}

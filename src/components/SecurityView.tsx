import { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  History,
  Loader2,
  Lock,
  PlusCircle,
  RotateCcw,
  ShieldCheck,
} from "lucide-react";
import {
  createRestorePoint,
  getSecurityCenterState,
  resetBaseline,
  revertAllRollbacks,
  revertRollbackEntry,
} from "../lib/tauri";
import type { SecurityCenterState } from "../types/system";

interface SecurityViewProps {
  isAdmin: boolean;
  onAfterRevert?: () => void;
}

export function SecurityView({ isAdmin, onAfterRevert }: SecurityViewProps) {
  const [state, setState] = useState<SecurityCenterState | null>(null);
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [creatingRp, setCreatingRp] = useState(false);
  const [rpDesc, setRpDesc] = useState("TunigPulse Backup Manual");
  const [feedback, setFeedback] = useState<{ ok: boolean; msg: string } | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const s = await getSecurityCenterState();
      setState(s);
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const handleRevertOne = async (tweakId: string) => {
    setBusyId(tweakId);
    setFeedback(null);
    try {
      const msg = await revertRollbackEntry(tweakId);
      setFeedback({ ok: true, msg });
      await load();
      onAfterRevert?.();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setBusyId(null);
    }
  };

  const handleRevertAll = async () => {
    setBusyId("ALL");
    setFeedback(null);
    try {
      const count = await revertAllRollbacks();
      setFeedback({
        ok: true,
        msg: `Se restauraron ${count} cambios al estado original de Windows.`,
      });
      await load();
      onAfterRevert?.();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setBusyId(null);
    }
  };

  const handleCreateRestorePoint = async () => {
    setCreatingRp(true);
    setFeedback(null);
    try {
      const msg = await createRestorePoint(rpDesc);
      setFeedback({ ok: true, msg });
      await load();
    } catch (err) {
      setFeedback({ ok: false, msg: String(err) });
    } finally {
      setCreatingRp(false);
    }
  };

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

      {/* Rollback Journal */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-start gap-3">
            <div className="p-2.5 rounded-xl bg-cyan-500/15 border border-cyan-500/25">
              <History className="w-5 h-5 text-cyan-400" />
            </div>
            <div>
              <h3 className="text-base font-bold text-white">
                Historial Transaccional de Cambios (Rollback Journal)
              </h3>
              <p className="text-xs text-zinc-400 mt-0.5 font-mono truncate max-w-xl">
                {state?.journalPath ?? "%APPDATA%\\TunigPulse\\journal.json"}
              </p>
            </div>
          </div>

          {state && state.entries.length > 0 && (
            <button
              disabled={busyId !== null}
              onClick={() => void handleRevertAll()}
              className="px-3.5 py-2 rounded-xl bg-rose-500/20 hover:bg-rose-500/30 text-rose-200 text-xs font-bold border border-rose-500/30 flex items-center gap-1.5 cursor-pointer"
            >
              <RotateCcw className="w-3.5 h-3.5" />
              Revertir todos ({state.entries.length})
            </button>
          )}
        </div>

        {loading && !state ? (
          <div className="py-8 flex items-center justify-center gap-2 text-xs text-zinc-400">
            <Loader2 className="w-4 h-4 animate-spin text-cyan-400" />
            Cargando backups...
          </div>
        ) : state && state.entries.length > 0 ? (
          <div className="space-y-2.5">
            {state.entries.map((entry) => (
              <div
                key={entry.id}
                className="rounded-xl bg-white/[0.02] border border-white/8 p-4 flex flex-wrap items-center justify-between gap-3"
              >
                <div className="space-y-1">
                  <div className="flex items-center gap-2">
                    <span className="text-sm font-semibold text-white">
                      {entry.tweakName}
                    </span>
                    <span className="text-[10px] px-2 py-0.5 rounded bg-white/5 text-zinc-400 border border-white/10">
                      {entry.category}
                    </span>
                  </div>
                  <p className="text-xs text-zinc-400">
                    {entry.summary} · Aplicado: {entry.appliedAt}
                  </p>
                </div>

                <button
                  disabled={busyId !== null}
                  onClick={() => void handleRevertOne(entry.tweakId)}
                  className="px-3 py-1.5 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
                >
                  {busyId === entry.tweakId ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <RotateCcw className="w-3.5 h-3.5" />
                  )}
                  Restaurar original
                </button>
              </div>
            ))}
          </div>
        ) : (
          <div className="rounded-xl border border-dashed border-white/10 p-6 text-center text-xs text-zinc-400">
            Todavía no aplicaste modificaciones desde Optimización Smart. Cuando actives un ajuste, su estado original aparecerá aquí.
          </div>
        )}
      </section>

      {/* Windows System Restore Points */}
      <section className="glass-panel rounded-2xl p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-start gap-3">
            <div className="p-2.5 rounded-xl bg-emerald-500/15 border border-emerald-500/25">
              <ShieldCheck className="w-5 h-5 text-emerald-400" />
            </div>
            <div>
              <h3 className="text-base font-bold text-white">
                Puntos de Restauración de Windows
              </h3>
              <p className="text-xs text-zinc-400 mt-0.5">
                Respaldo oficial del sistema antes de hacer cambios importantes en la PC.
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={rpDesc}
              onChange={(e) => setRpDesc(e.target.value)}
              className="px-3 py-1.5 rounded-xl bg-[#090c12] border border-white/10 text-xs text-white focus:outline-none"
            />
            <button
              disabled={!isAdmin || creatingRp}
              onClick={() => void handleCreateRestorePoint()}
              title={isAdmin ? "Crear punto de restauración" : "Requiere permisos de Administrador"}
              className="px-3.5 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-45 text-slate-950 text-xs font-bold flex items-center gap-1.5 cursor-pointer"
            >
              {!isAdmin ? (
                <Lock className="w-3.5 h-3.5" />
              ) : creatingRp ? (
                <Loader2 className="w-3.5 h-3.5 animate-spin" />
              ) : (
                <PlusCircle className="w-3.5 h-3.5" />
              )}
              {!isAdmin
                ? "Requiere Admin"
                : creatingRp
                ? "Creando..."
                : "Crear Punto Ahora"}
            </button>
          </div>
        </div>

        {state && state.restorePoints.length > 0 ? (
          <div className="space-y-2">
            {state.restorePoints.map((rp) => (
              <div
                key={rp.sequenceNumber}
                className="rounded-xl bg-white/[0.02] border border-white/8 px-4 py-3 flex items-center justify-between text-xs"
              >
                <div>
                  <span className="font-semibold text-white">
                    #{rp.sequenceNumber} · {rp.description}
                  </span>
                  <span className="block text-[11px] text-zinc-500 mt-0.5">
                    {rp.restorePointType}
                  </span>
                </div>
                <span className="font-mono text-zinc-400">{rp.creationTime}</span>
              </div>
            ))}
          </div>
        ) : (
          <div className="rounded-xl border border-dashed border-white/10 p-5 text-center text-xs text-zinc-400">
            No se encontraron puntos de restauración recientes (o Protección del Sistema no está activa en la unidad C:).
          </div>
        )}
      </section>

      {/* Baseline Snapshot Reset */}
      <section className="glass-panel rounded-2xl p-5 flex flex-wrap items-center justify-between gap-4">
        <div>
          <h3 className="text-sm font-bold text-white">
            Línea Base "Antes vs. Después"
          </h3>
          <p className="text-xs text-zinc-400 mt-0.5">
            TunigPulse guarda el estado inicial de tu primer escaneo para mostrar cuánto mejoraste tu PC. Podés reiniciarla para tomar una nueva referencia.
          </p>
        </div>
        <button
          onClick={() => {
            void resetBaseline().then(() => {
              setFeedback({
                ok: true,
                msg: "Línea base reiniciada. El próximo escaneo tomará el estado actual como punto de partida.",
              });
              onAfterRevert?.();
            });
          }}
          className="px-3.5 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 cursor-pointer"
        >
          Reiniciar línea base
        </button>
      </section>
    </div>
  );
}

import { useEffect, useState } from "react";
import {
  AlertTriangle,
  ArrowDownToLine,
  CheckCircle2,
  ExternalLink,
  Loader2,
  RefreshCw,
  ShieldCheck,
  X,
} from "lucide-react";
import {
  checkAppUpdate,
  downloadAndLaunchUpdate,
  openExternalUrl,
} from "../lib/tauri";
import type { AppUpdateInfo } from "../types/system";

interface UpdateModalProps {
  initialInfo?: AppUpdateInfo | null;
  onClose: () => void;
}

export function UpdateModal({ initialInfo, onClose }: UpdateModalProps) {
  const [info, setInfo] = useState<AppUpdateInfo | null>(initialInfo ?? null);
  const [loading, setLoading] = useState(!initialInfo);
  const [downloading, setDownloading] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const checkNow = async () => {
    setLoading(true);
    setErrorMsg(null);
    try {
      const res = await checkAppUpdate();
      setInfo(res);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (!initialInfo) {
      void checkNow();
    }
  }, [initialInfo]);

  const handleInstall = async () => {
    if (!info?.installerUrl || downloading) return;
    setDownloading(true);
    setErrorMsg(null);
    try {
      const msg = await downloadAndLaunchUpdate(
        info.installerUrl,
        info.expectedSha256
      );
      setStatusMsg(msg);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setDownloading(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="glass-panel rounded-2xl max-w-lg w-full p-5 space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="text-base font-bold text-white flex items-center gap-2">
            <ArrowDownToLine className="w-5 h-5 text-cyan-400" />
            Actualizaciones de TunigPulse
          </h2>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-white/10 text-zinc-400 hover:text-white cursor-pointer"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {loading ? (
          <div className="py-10 flex items-center justify-center gap-2 text-xs text-zinc-400">
            <span className="inline-flex animate-spin">
              <Loader2 className="w-4 h-4 text-cyan-400" />
            </span>
            Consultando GitHub Releases (Patoma89/tunigpulse)...
          </div>
        ) : errorMsg ? (
          <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 p-4 text-xs text-rose-200 flex items-start gap-2 overflow-hidden">
            <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0 mt-0.5" />
            <span className="min-w-0 break-words leading-relaxed">
              No se pudo consultar actualizaciones: {errorMsg}
            </span>
          </div>
        ) : (
          info && (
            <div className="space-y-4 text-xs">
              <div className="rounded-xl bg-white/[0.03] border border-white/8 p-4 flex items-center justify-between">
                <div>
                  <span className="text-zinc-400 block">Versión instalada</span>
                  <strong className="text-white text-sm">v{info.currentVersion}</strong>
                </div>
                <div className="text-right">
                  <span className="text-zinc-400 block">Última en GitHub</span>
                  <strong className="text-cyan-300 text-sm">v{info.latestVersion}</strong>
                </div>
              </div>

              {info.updateAvailable ? (
                <div className="rounded-xl border border-cyan-500/30 bg-cyan-500/10 p-4 space-y-2">
                  <p className="font-bold text-cyan-200">
                    ¡Hay una nueva versión disponible (v{info.latestVersion})!
                  </p>
                  {info.expectedSha256 && (
                    <p className="text-[11px] text-emerald-300 flex items-center gap-1.5 font-mono">
                      <ShieldCheck className="w-3.5 h-3.5 shrink-0" />
                      Verificación SHA-256 lista ({info.expectedSha256.slice(0, 14)}...)
                    </p>
                  )}
                  {info.publishedAt && (
                    <p className="text-[11px] text-zinc-400">Publicada el {info.publishedAt}</p>
                  )}
                  {info.releaseNotes && (
                    <pre className="text-[11px] text-zinc-200 font-sans whitespace-pre-wrap max-h-40 overflow-y-auto pt-1 border-t border-white/10">
                      {info.releaseNotes}
                    </pre>
                  )}
                </div>
              ) : (
                <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 p-4 text-emerald-200 flex items-center gap-2">
                  <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                  <span>Ya tenés instalada la última versión oficial de TunigPulse.</span>
                </div>
              )}

              {statusMsg && (
                <div className="rounded-xl border border-emerald-500/30 bg-emerald-500/10 p-3 text-emerald-200">
                  {statusMsg}
                </div>
              )}
            </div>
          )
        )}

        <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
          <button
            onClick={() => void checkNow()}
            disabled={loading}
            className="px-3 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-300 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
          >
            <span className={loading ? "inline-flex animate-spin" : "inline-flex"}>
              <RefreshCw className="w-3.5 h-3.5" />
            </span>
            Reintentar
          </button>

          <div className="flex items-center gap-2">
            {info && (
              <button
                onClick={() => void openExternalUrl(info.releaseUrl)}
                className="px-3 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-1.5 cursor-pointer"
              >
                Ver en GitHub
                <ExternalLink className="w-3.5 h-3.5" />
              </button>
            )}
            {info?.updateAvailable && info.installerUrl && (
              <button
                disabled={downloading}
                onClick={() => void handleInstall()}
                className="px-4 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 disabled:opacity-50 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
              >
                {downloading ? (
                  <span className="inline-flex animate-spin">
                    <Loader2 className="w-4 h-4" />
                  </span>
                ) : (
                  <ArrowDownToLine className="w-4 h-4" />
                )}
                {downloading ? "Descargando..." : "Descargar e Instalar"}
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

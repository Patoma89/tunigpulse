import { useEffect, useState } from "react";
import { Check, Copy, EyeOff, FileText, Loader2, X } from "lucide-react";
import { fetchSupportReport, getAppSettings, saveAppSettings } from "../lib/tauri";

interface SupportReportModalProps {
  onClose: () => void;
}

export function SupportReportModal({ onClose }: SupportReportModalProps) {
  const [report, setReport] = useState<string>("");
  const [loading, setLoading] = useState(true);
  const [privacyMode, setPrivacyMode] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let active = true;
    const init = async () => {
      setLoading(true);
      let initialPrivacy = false;
      try {
        const cfg = await getAppSettings();
        initialPrivacy = cfg.privacyMode;
        if (active) setPrivacyMode(initialPrivacy);
      } catch {
        // Use default privacy setting
      }
      try {
        const res = await fetchSupportReport(initialPrivacy);
        if (active) setReport(res);
      } catch (err) {
        if (active) setReport(`Error generando reporte: ${String(err)}`);
      } finally {
        if (active) setLoading(false);
      }
    };
    void init();
    return () => {
      active = false;
    };
  }, []);

  const handleTogglePrivacy = (checked: boolean) => {
    setPrivacyMode(checked);
    setLoading(true);
    void getAppSettings()
      .then((cfg) => saveAppSettings({ ...cfg, privacyMode: checked }))
      .catch(() => {});
    void fetchSupportReport(checked)
      .then((res) => setReport(res))
      .catch((err) => setReport(`Error generando reporte: ${String(err)}`))
      .finally(() => setLoading(false));
  };

  const handleCopy = async () => {
    if (!report) return;
    await navigator.clipboard.writeText(report);
    setCopied(true);
    setTimeout(() => setCopied(false), 2500);
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="glass-panel rounded-2xl max-w-3xl w-full p-5 space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <FileText className="w-5 h-5 text-emerald-400" />
            <div>
              <h2 className="text-base font-bold text-white">
                Reporte de Soporte para Discord
              </h2>
              <p className="text-xs text-zinc-400">
                Incluye specs, hallazgos, minidumps BSOD y errores críticos recientes.
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-white/10 text-zinc-400 hover:text-white cursor-pointer"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        <div className="rounded-xl bg-[#080b12] border border-white/10 p-4 max-h-[420px] overflow-auto">
          {loading ? (
            <div className="flex items-center justify-center gap-2 py-12 text-sm text-zinc-400">
              <span className="inline-flex animate-spin">
                <Loader2 className="w-4 h-4 text-cyan-400" />
              </span>
              Leyendo Visor de Eventos y Minidumps...
            </div>
          ) : (
            <pre className="text-xs text-zinc-200 font-mono whitespace-pre-wrap break-words leading-relaxed">
              {report}
            </pre>
          )}
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <label className="text-xs text-zinc-300 flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={privacyMode}
              onChange={(e) => handleTogglePrivacy(e.target.checked)}
              className="accent-cyan-400"
            />
            <EyeOff className="w-3.5 h-3.5 text-cyan-400" />
            Modo Privacidad (ocultar PC, usuario e IP local)
          </label>

          <div className="flex justify-end gap-2.5">
            <button
              onClick={onClose}
              className="px-3.5 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-300 text-xs font-medium border border-white/10 cursor-pointer"
            >
              Cerrar
            </button>
            <button
              disabled={loading || !report}
              onClick={handleCopy}
              className="px-4 py-2 rounded-xl bg-emerald-500 hover:bg-emerald-400 disabled:opacity-50 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
            >
              {copied ? <Check className="w-4 h-4" /> : <Copy className="w-4 h-4" />}
              {copied ? "¡Copiado al portapapeles!" : "Copiar Reporte Completo"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

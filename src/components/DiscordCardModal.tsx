import { useEffect, useRef, useState } from "react";
import { Check, Copy, Download, Share2, X } from "lucide-react";
import { getSkinById, type SkinId } from "../lib/skins";
import type { SystemAuditResponse } from "../types/system";

interface DiscordCardModalProps {
  audit: SystemAuditResponse;
  skinId: SkinId;
  onClose: () => void;
}

function drawFlexCard(
  canvas: HTMLCanvasElement,
  audit: SystemAuditResponse,
  skinId: SkinId
) {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const W = 1200;
  const H = 630;
  canvas.width = W;
  canvas.height = H;

  const theme = getSkinById(skinId).canvasTheme;
  const p = audit.profile;
  const gpu = p.gpus[0];
  const primaryDisk =
    p.disks.find((d) => d.mountPoints.some((m) => m.startsWith("C:"))) ?? p.disks[0];
  const primaryMon = p.monitors.find((m) => m.isPrimary) ?? p.monitors[0];

  // Background gradient
  const bg = ctx.createLinearGradient(0, 0, W, H);
  bg.addColorStop(0, theme.bgStart);
  bg.addColorStop(0.55, theme.bgMid);
  bg.addColorStop(1, theme.bgEnd);
  ctx.fillStyle = bg;
  ctx.fillRect(0, 0, W, H);

  // Subtle glow orbs
  const glow1 = ctx.createRadialGradient(200, 120, 20, 200, 120, 380);
  glow1.addColorStop(0, theme.glow1);
  glow1.addColorStop(1, "rgba(0, 0, 0, 0)");
  ctx.fillStyle = glow1;
  ctx.fillRect(0, 0, W, H);

  const glow2 = ctx.createRadialGradient(1020, 520, 20, 1020, 520, 380);
  glow2.addColorStop(0, theme.glow2);
  glow2.addColorStop(1, "rgba(0, 0, 0, 0)");
  ctx.fillStyle = glow2;
  ctx.fillRect(0, 0, W, H);

  // Outer card frame
  ctx.strokeStyle = "rgba(255, 255, 255, 0.10)";
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.roundRect(24, 24, W - 48, H - 48, 28);
  ctx.stroke();

  // Header
  ctx.fillStyle = theme.brandColor;
  ctx.font = "700 28px 'Segoe UI', sans-serif";
  ctx.fillText("TUNIGPULSE", 64, 86);

  ctx.fillStyle = "#94a3b8";
  ctx.font = "500 18px 'Segoe UI', sans-serif";
  ctx.fillText(
    `HARDWARE SPEC CARD  ·  ${p.os.osVersion}  ·  ${p.os.chassis.toUpperCase()}`,
    64,
    118
  );

  // Score ring on top right
  const cx = 1060;
  const cy = 105;
  const radius = 44;
  ctx.beginPath();
  ctx.arc(cx, cy, radius, 0, Math.PI * 2);
  ctx.strokeStyle = "rgba(255,255,255,0.1)";
  ctx.lineWidth = 9;
  ctx.stroke();

  const scorePct = Math.max(0, Math.min(1, audit.healthScore / 100));
  ctx.beginPath();
  ctx.arc(cx, cy, radius, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * scorePct);
  ctx.strokeStyle =
    audit.healthScore >= 85
      ? "#34d399"
      : audit.healthScore >= 65
      ? "#fbbf24"
      : "#fb7185";
  ctx.lineWidth = 9;
  ctx.lineCap = "round";
  ctx.stroke();

  ctx.fillStyle = "#ffffff";
  ctx.font = "700 28px 'Segoe UI', sans-serif";
  ctx.textAlign = "center";
  ctx.fillText(`${audit.healthScore}`, cx, cy + 10);
  ctx.fillStyle = "#94a3b8";
  ctx.font = "600 13px 'Segoe UI', sans-serif";
  ctx.fillText("HEALTH SCORE", cx, cy + 72);
  ctx.textAlign = "left";

  // Spec boxes
  const boxes = [
    {
      label: "PROCESADOR",
      value: p.cpu.name,
      sub: `${p.cpu.physicalCores} Núcleos / ${p.cpu.logicalCores} Hilos · Plan ${p.powerAndGaming.activePlanName}`,
      accent: theme.boxAccents[0],
    },
    {
      label: "PLACA DE VIDEO",
      value: gpu ? gpu.name : "GPU Integrada",
      sub: gpu
        ? `${gpu.vramGb > 0 ? `${gpu.vramGb.toFixed(0)} GB VRAM` : "Shared"} · Driver ${gpu.driverVersion}`
        : "Sin GPU dedicada",
      accent: theme.boxAccents[1],
    },
    {
      label: "MEMORIA RAM",
      value: `${p.ram.totalGb.toFixed(0)} GB ${p.ram.memoryType} @ ${p.ram.configuredSpeedMhz} MT/s`,
      sub: `${p.ram.channelMode} · ${p.ram.moduleCount} módulos instalados`,
      accent: theme.boxAccents[2],
    },
    {
      label: "ALMACENAMIENTO & PANTALLA",
      value: primaryDisk
        ? `${primaryDisk.model} (${primaryDisk.totalGb.toFixed(0)} GB)`
        : "Almacenamiento",
      sub: primaryMon
        ? `${primaryMon.width}x${primaryMon.height} @ ${primaryMon.currentHz} Hz · SMART ${primaryDisk?.healthStatus ?? "OK"}`
        : "Monitor estándar",
      accent: theme.boxAccents[3],
    },
  ];

  const startY = 175;
  const cardW = 524;
  const cardH = 165;
  const gapX = 24;
  const gapY = 22;

  boxes.forEach((b, idx) => {
    const col = idx % 2;
    const row = Math.floor(idx / 2);
    const x = 64 + col * (cardW + gapX);
    const y = startY + row * (cardH + gapY);

    ctx.fillStyle = "rgba(255, 255, 255, 0.04)";
    ctx.beginPath();
    ctx.roundRect(x, y, cardW, cardH, 18);
    ctx.fill();

    ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
    ctx.lineWidth = 1.5;
    ctx.stroke();

    ctx.fillStyle = b.accent;
    ctx.font = "700 13px 'Segoe UI', sans-serif";
    ctx.fillText(b.label, x + 22, y + 34);

    ctx.fillStyle = "#f8fafc";
    ctx.font = "700 22px 'Segoe UI', sans-serif";
    const clipped = b.value.length > 36 ? b.value.slice(0, 34) + "..." : b.value;
    ctx.fillText(clipped, x + 22, y + 78);

    ctx.fillStyle = "#94a3b8";
    ctx.font = "500 16px 'Segoe UI', sans-serif";
    const subClipped = b.sub.length > 52 ? b.sub.slice(0, 50) + "..." : b.sub;
    ctx.fillText(subClipped, x + 22, y + 122);
  });

  // Footer + Baseline improvement delta
  const currentCFree = primaryDisk?.freeGb ?? 0;
  const scoreDelta = audit.baseline
    ? audit.healthScore - audit.baseline.initialHealthScore
    : 0;
  const diskDelta = audit.baseline
    ? Number((currentCFree - audit.baseline.initialCFreeGb).toFixed(1))
    : 0;

  if (scoreDelta > 0 || diskDelta >= 0.5) {
    const parts: string[] = [];
    if (scoreDelta > 0) parts.push(`+${scoreDelta} SCORE`);
    if (diskDelta >= 0.5) parts.push(`+${diskDelta} GB EN C:`);
    ctx.fillStyle = "#34d399";
    ctx.font = "700 15px 'Segoe UI', sans-serif";
    ctx.fillText(`MEJORA CON TUNIGPULSE: ${parts.join("  ·  ")}`, 64, 548);
  }

  ctx.fillStyle = "#64748b";
  ctx.font = "500 15px 'Segoe UI', sans-serif";
  ctx.fillText(
    `Generado con TunigPulse v1.0.0 · ${p.scannedAt} · Listo para compartir en Discord`,
    64,
    578
  );
}

export function DiscordCardModal({
  audit,
  skinId,
  onClose,
}: DiscordCardModalProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [copiedPng, setCopiedPng] = useState(false);
  const [copiedText, setCopiedText] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    if (canvasRef.current) {
      drawFlexCard(canvasRef.current, audit, skinId);
    }
  }, [audit, skinId]);

  const handleCopyPng = async () => {
    setErrorMsg(null);
    const canvas = canvasRef.current;
    if (!canvas) return;
    try {
      const blob = await new Promise<Blob | null>((resolve) =>
        canvas.toBlob(resolve, "image/png")
      );
      if (!blob) throw new Error("No se pudo generar la imagen PNG.");
      await navigator.clipboard.write([
        new ClipboardItem({ "image/png": blob }),
      ]);
      setCopiedPng(true);
      setTimeout(() => setCopiedPng(false), 2500);
    } catch {
      setErrorMsg(
        "El portapapeles de imagen no está disponible aquí. Usá 'Descargar PNG' y arrastrala a Discord."
      );
    }
  };

  const handleDownloadPng = () => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const link = document.createElement("a");
    link.download = `tunigpulse-specs-${audit.profile.os.hostname.toLowerCase()}.png`;
    link.href = canvas.toDataURL("image/png");
    link.click();
  };

  const handleCopyMarkdown = async () => {
    const p = audit.profile;
    const gpu = p.gpus[0];
    const mon = p.monitors.find((m) => m.isPrimary) ?? p.monitors[0];
    const text = [
      `**TunigPulse Spec Card** (Score: **${audit.healthScore}/100**)`,
      `• **CPU:** ${p.cpu.name} (${p.cpu.physicalCores}C/${p.cpu.logicalCores}T)`,
      `• **GPU:** ${gpu ? `${gpu.name} (${gpu.vramGb.toFixed(0)} GB VRAM)` : "Integrada"}`,
      `• **RAM:** ${p.ram.totalGb.toFixed(0)} GB ${p.ram.memoryType} @ ${p.ram.configuredSpeedMhz} MT/s (${p.ram.channelMode})`,
      `• **Monitor:** ${mon ? `${mon.width}x${mon.height} @ ${mon.currentHz}Hz` : "N/D"}`,
      `• **OS:** ${p.os.osVersion} · Plan: ${p.powerAndGaming.activePlanName}`,
    ].join("\n");
    await navigator.clipboard.writeText(text);
    setCopiedText(true);
    setTimeout(() => setCopiedText(false), 2500);
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="glass-panel rounded-2xl max-w-4xl w-full p-5 space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Share2 className="w-5 h-5 text-cyan-400" />
            <h2 className="text-base font-bold text-white">
              Tarjeta de Specs para Discord
            </h2>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg hover:bg-white/10 text-zinc-400 hover:text-white cursor-pointer"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        <div className="rounded-xl overflow-hidden border border-white/10 bg-[#080b12]">
          <canvas ref={canvasRef} className="w-full h-auto block" />
        </div>

        {errorMsg && (
          <p className="text-xs text-amber-300 bg-amber-500/10 border border-amber-500/25 rounded-lg px-3 py-2">
            {errorMsg}
          </p>
        )}

        <div className="flex flex-wrap items-center justify-end gap-2.5">
          <button
            onClick={handleCopyMarkdown}
            className="px-3.5 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-2 cursor-pointer"
          >
            {copiedText ? <Check className="w-4 h-4 text-emerald-400" /> : <Copy className="w-4 h-4" />}
            {copiedText ? "Texto copiado" : "Copiar Texto Discord"}
          </button>
          <button
            onClick={handleDownloadPng}
            className="px-3.5 py-2 rounded-xl bg-white/5 hover:bg-white/10 text-zinc-200 text-xs font-medium border border-white/10 flex items-center gap-2 cursor-pointer"
          >
            <Download className="w-4 h-4" />
            Descargar PNG
          </button>
          <button
            onClick={handleCopyPng}
            className="px-4 py-2 rounded-xl bg-cyan-500 hover:bg-cyan-400 text-slate-950 text-xs font-bold flex items-center gap-2 cursor-pointer"
          >
            {copiedPng ? <Check className="w-4 h-4" /> : <Copy className="w-4 h-4" />}
            {copiedPng ? "¡Imagen copiada!" : "Copiar PNG (Ctrl+V en Discord)"}
          </button>
        </div>
      </div>
    </div>
  );
}

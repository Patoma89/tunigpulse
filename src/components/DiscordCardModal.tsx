import { useEffect, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { Check, Copy, Download, EyeOff, Gauge, Share2, X } from "lucide-react";
import { getSkinById, SKINS, type SkinId } from "../lib/skins";
import { getAppSettings, getBenchmarkHistory } from "../lib/tauri";
import type { BenchmarkResult, SystemAuditResponse } from "../types/system";

interface DiscordCardModalProps {
  audit: SystemAuditResponse;
  skinId: SkinId;
  onClose: () => void;
}

function fitText(
  ctx: CanvasRenderingContext2D,
  text: string,
  maxWidth: number
): string {
  if (ctx.measureText(text).width <= maxWidth) return text;
  let end = text.length;
  while (end > 3 && ctx.measureText(`${text.slice(0, end)}...`).width > maxWidth) {
    end--;
  }
  return `${text.slice(0, end).trimEnd()}...`;
}

function drawFlexCard(
  canvas: HTMLCanvasElement,
  audit: SystemAuditResponse,
  skinId: SkinId,
  latestBench: BenchmarkResult | null,
  appVersion: string
) {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const W = 1280;
  const H = 760;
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

  // Glow orbs
  const glow1 = ctx.createRadialGradient(220, 120, 20, 220, 120, 440);
  glow1.addColorStop(0, theme.glow1);
  glow1.addColorStop(1, "rgba(0, 0, 0, 0)");
  ctx.fillStyle = glow1;
  ctx.fillRect(0, 0, W, H);

  const glow2 = ctx.createRadialGradient(1080, 620, 20, 1080, 620, 440);
  glow2.addColorStop(0, theme.glow2);
  glow2.addColorStop(1, "rgba(0, 0, 0, 0)");
  ctx.fillStyle = glow2;
  ctx.fillRect(0, 0, W, H);

  // Subtle background grid
  ctx.strokeStyle = "rgba(255, 255, 255, 0.025)";
  ctx.lineWidth = 1;
  for (let gx = 48; gx < W; gx += 48) {
    ctx.beginPath();
    ctx.moveTo(gx, 24);
    ctx.lineTo(gx, H - 24);
    ctx.stroke();
  }
  for (let gy = 48; gy < H; gy += 48) {
    ctx.beginPath();
    ctx.moveTo(24, gy);
    ctx.lineTo(W - 24, gy);
    ctx.stroke();
  }

  // Outer card frame
  ctx.strokeStyle = "rgba(255, 255, 255, 0.12)";
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.roundRect(24, 24, W - 48, H - 48, 28);
  ctx.stroke();

  // Header left (strictly constrained to x=64..980)
  ctx.fillStyle = theme.brandColor;
  ctx.font = "800 32px 'Segoe UI', sans-serif";
  ctx.fillText("TUNIGPULSE", 64, 88);

  // Version pill
  ctx.fillStyle = "rgba(255,255,255,0.08)";
  ctx.beginPath();
  ctx.roundRect(272, 62, 74, 28, 14);
  ctx.fill();
  ctx.fillStyle = theme.brandColor;
  ctx.font = "700 13px 'Segoe UI', sans-serif";
  ctx.fillText(`v${appVersion}`, 290, 81);

  ctx.fillStyle = "#94a3b8";
  ctx.font = "500 17px 'Segoe UI', sans-serif";
  const subtitle = `${p.os.osVersion}  ·  ${
    p.os.chassis === "laptop" ? "NOTEBOOK" : "DESKTOP"
  }  ·  Plan ${p.powerAndGaming.activePlanName}`;
  ctx.fillText(fitText(ctx, subtitle, 900), 64, 128);

  // Score Ring on top right (cx=1150, cy=96, r=42)
  const cx = 1150;
  const cy = 92;
  const radius = 40;
  ctx.beginPath();
  ctx.arc(cx, cy, radius, 0, Math.PI * 2);
  ctx.strokeStyle = "rgba(255,255,255,0.12)";
  ctx.lineWidth = 8;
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
  ctx.lineWidth = 8;
  ctx.lineCap = "round";
  ctx.stroke();

  ctx.fillStyle = "#ffffff";
  ctx.font = "800 26px 'Segoe UI', sans-serif";
  ctx.textAlign = "center";
  ctx.fillText(`${audit.healthScore}`, cx, cy + 9);
  ctx.fillStyle = "#94a3b8";
  ctx.font = "700 11px 'Segoe UI', sans-serif";
  ctx.fillText("HEALTH SCORE", cx, cy + 62);
  ctx.textAlign = "left";

  // Header separator
  ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(64, 170);
  ctx.lineTo(W - 64, 170);
  ctx.stroke();

  // 6 Spec Cards (2 cols x 3 rows)
  const totalStorageGb = p.disks.reduce((acc, d) => acc + d.totalGb, 0);
  const totalFreeGb = p.disks.reduce((acc, d) => acc + d.freeGb, 0);

  const boxes = [
    {
      label: "PROCESADOR",
      value: p.cpu.name,
      sub1: `${p.cpu.physicalCores} Núcleos / ${p.cpu.logicalCores} Hilos · Socket ${p.cpu.socket}`,
      sub2: `L3: ${p.cpu.l3CacheKb >= 1024 ? `${(p.cpu.l3CacheKb / 1024).toFixed(0)} MB` : "N/D"} · Base ${p.cpu.baseClockMhz} MHz`,
      accent: theme.boxAccents[0],
    },
    {
      label: "PLACA DE VIDEO",
      value: gpu ? gpu.name : "Gráficos Integrados",
      sub1: gpu
        ? `${gpu.vramGb > 0 ? `${gpu.vramGb.toFixed(0)} GB VRAM` : "Memoria compartida"} · Driver ${gpu.driverVersion}`
        : "Sin GPU dedicada",
      sub2: `ReBAR: ${
        gpu?.rebarEnabled === null || gpu?.rebarEnabled === undefined
          ? "N/D"
          : gpu.rebarEnabled
          ? "Activo"
          : "Apagado"
      } · HAGS: ${p.powerAndGaming.hagsEnabled ? "ON" : "OFF"}`,
      accent: theme.boxAccents[1],
    },
    {
      label: "MOTHERBOARD & BIOS",
      value: `${p.motherboard.manufacturer} ${p.motherboard.product}`,
      sub1: `BIOS ${p.motherboard.biosVersion}${
        p.motherboard.biosDate ? ` (${p.motherboard.biosDate})` : ""
      }`,
      sub2: `Secure Boot: ${
        p.motherboard.secureBootEnabled ? "ON" : "OFF"
      } · TPM 2.0: ${p.motherboard.tpmPresent ? "OK" : "N/D"}`,
      accent: theme.boxAccents[2],
    },
    {
      label: "MEMORIA RAM",
      value: `${p.ram.totalGb.toFixed(0)} GB ${p.ram.memoryType} @ ${p.ram.configuredSpeedMhz} MT/s`,
      sub1: `${p.ram.channelMode} · ${p.ram.moduleCount} de ${p.ram.totalSlots} slots ocupados`,
      sub2: p.ram.suspectedNoXmp
        ? "Aviso: XMP/EXPO posiblemente desactivado"
        : `Velocidad SPD nominal: ${p.ram.ratedSpeedMhz} MT/s`,
      accent: theme.boxAccents[3],
    },
    {
      label: "ALMACENAMIENTO",
      value: primaryDisk
        ? `${primaryDisk.model} (${primaryDisk.totalGb.toFixed(0)} GB)`
        : "Almacenamiento",
      sub1: `${p.disks.length} unidad(es) · ${totalFreeGb.toFixed(0)} / ${totalStorageGb.toFixed(0)} GB libres`,
      sub2: `SMART: ${primaryDisk?.healthStatus ?? "OK"}${
        primaryDisk?.temperatureC ? ` · Temp: ${primaryDisk.temperatureC}°C` : ""
      }`,
      accent: theme.boxAccents[0],
    },
    {
      label: "MONITOR & GAMING",
      value: primaryMon
        ? `${primaryMon.friendlyName} (${primaryMon.width}x${primaryMon.height})`
        : "Monitor estándar",
      sub1: primaryMon
        ? `Refresco: ${primaryMon.currentHz} Hz (Máx ${primaryMon.maxSupportedHz} Hz)`
        : "Sin monitor detectado",
      sub2: `Modo Juego: ${
        p.powerAndGaming.gameModeEnabled ? "ON" : "OFF"
      } · GameDVR: ${p.powerAndGaming.gameDvrBackgroundRecording ? "ON" : "OFF"}`,
      accent: theme.boxAccents[1],
    },
  ];

  const startY = 192;
  const cardW = 564;
  const cardH = 134;
  const gapX = 24;
  const gapY = 18;
  const textMaxW = cardW - 44;

  boxes.forEach((b, idx) => {
    const col = idx % 2;
    const row = Math.floor(idx / 2);
    const x = 64 + col * (cardW + gapX);
    const y = startY + row * (cardH + gapY);

    ctx.fillStyle = "rgba(255, 255, 255, 0.04)";
    ctx.beginPath();
    ctx.roundRect(x, y, cardW, cardH, 18);
    ctx.fill();

    ctx.strokeStyle = "rgba(255, 255, 255, 0.09)";
    ctx.lineWidth = 1.5;
    ctx.stroke();

    // Accent bar on left edge
    ctx.fillStyle = b.accent;
    ctx.beginPath();
    ctx.roundRect(x + 12, y + 20, 4, cardH - 40, 2);
    ctx.fill();

    ctx.fillStyle = b.accent;
    ctx.font = "700 12px 'Segoe UI', sans-serif";
    ctx.fillText(b.label, x + 28, y + 32);

    ctx.fillStyle = "#f8fafc";
    ctx.font = "700 20px 'Segoe UI', sans-serif";
    ctx.fillText(fitText(ctx, b.value, textMaxW - 8), x + 28, y + 66);

    ctx.fillStyle = "#cbd5e1";
    ctx.font = "500 14px 'Segoe UI', sans-serif";
    ctx.fillText(fitText(ctx, b.sub1, textMaxW - 8), x + 28, y + 96);

    ctx.fillStyle = "#94a3b8";
    ctx.font = "500 13px 'Segoe UI', sans-serif";
    ctx.fillText(fitText(ctx, b.sub2, textMaxW - 8), x + 28, y + 118);
  });

  // Footer divider
  ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(64, 654);
  ctx.lineTo(W - 64, 654);
  ctx.stroke();

  // Baseline delta
  const currentCFree = primaryDisk?.freeGb ?? 0;
  const scoreDelta = audit.baseline
    ? audit.healthScore - audit.baseline.initialHealthScore
    : 0;
  const diskDelta = audit.baseline
    ? Number((currentCFree - audit.baseline.initialCFreeGb).toFixed(1))
    : 0;

  if (latestBench) {
    ctx.fillStyle = "rgba(34, 211, 238, 0.12)";
    ctx.beginPath();
    ctx.roundRect(64, 662, W - 128, 30, 10);
    ctx.fill();
    ctx.fillStyle = "#67e8f9";
    ctx.font = "700 13px 'Segoe UI', sans-serif";
    const benchCpu = latestBench.cpuScore ?? latestBench.cpuMultiScore;
    const benchLine = latestBench.ramScore
      ? `BENCHMARK HARDWARE: ${latestBench.overallScore.toLocaleString()} PTS (${latestBench.tierLabel})  ·  CPU ${benchCpu}  ·  GPU ${latestBench.gpuScore}  ·  RAM ${latestBench.ramScore}  ·  SSD ${latestBench.ssdScore}`
      : `BENCHMARK EXPRESS: ${latestBench.overallScore.toLocaleString()} PTS (${latestBench.tierLabel})  ·  CPU ${benchCpu}  ·  GPU ${latestBench.gpuScore} (${latestBench.gpuBackend})  ·  SSD ${latestBench.ssdSeqReadMbps.toFixed(0)} MB/s`;
    ctx.fillText(fitText(ctx, benchLine, W - 156), 80, 682);
  } else if (scoreDelta > 0 || diskDelta >= 0.5) {
    const parts: string[] = [];
    if (scoreDelta > 0) parts.push(`+${scoreDelta} SCORE`);
    if (diskDelta >= 0.5) parts.push(`+${diskDelta} GB EN C:`);
    ctx.fillStyle = "#34d399";
    ctx.font = "700 14px 'Segoe UI', sans-serif";
    ctx.fillText(`MEJORA CON TUNIGPULSE: ${parts.join("  ·  ")}`, 64, 684);
  }

  ctx.fillStyle = "#64748b";
  ctx.font = "500 14px 'Segoe UI', sans-serif";
  ctx.fillText(
    fitText(
      ctx,
      `Generado con TunigPulse v${appVersion} · por Patoma89 · ${p.scannedAt}`,
      820
    ),
    64,
    716
  );

  ctx.textAlign = "right";
  ctx.fillStyle = theme.brandColor;
  ctx.font = "600 14px 'Segoe UI', sans-serif";
  ctx.fillText("patoma89.github.io/tunigpulse", W - 64, 716);
  ctx.textAlign = "left";
}

export function DiscordCardModal({
  audit,
  skinId,
  onClose,
}: DiscordCardModalProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [previewSkin, setPreviewSkin] = useState<SkinId>(skinId);
  const [latestBench, setLatestBench] = useState<BenchmarkResult | null>(null);
  const [includeBenchmark, setIncludeBenchmark] = useState(true);
  const [privacyMode, setPrivacyMode] = useState(false);
  const [appVersion, setAppVersion] = useState("2.0.3");
  const [copiedPng, setCopiedPng] = useState(false);
  const [copiedText, setCopiedText] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    void Promise.all([
      getBenchmarkHistory().catch(() => [] as BenchmarkResult[]),
      getAppSettings().catch(() => null),
      getVersion().catch(() => "2.0.3"),
    ]).then(([items, cfg, version]) => {
      if (!active) return;
      setLatestBench(items[0] ?? null);
      if (cfg) setPrivacyMode(cfg.privacyMode);
      setAppVersion(version);
    });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (canvasRef.current) {
      drawFlexCard(
        canvasRef.current,
        audit,
        previewSkin,
        includeBenchmark ? latestBench : null,
        appVersion
      );
    }
  }, [audit, previewSkin, includeBenchmark, latestBench, appVersion]);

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
    link.download = privacyMode
      ? "tunigpulse-specs.png"
      : `tunigpulse-specs-${audit.profile.os.hostname.toLowerCase()}.png`;
    link.href = canvas.toDataURL("image/png");
    link.click();
  };

  const handleCopyMarkdown = async () => {
    const p = audit.profile;
    const gpu = p.gpus[0];
    const mon = p.monitors.find((m) => m.isPrimary) ?? p.monitors[0];
    const lines = [
      `**TunigPulse Spec Card** (Score: **${audit.healthScore}/100**)`,
      `• **CPU:** ${p.cpu.name} (${p.cpu.physicalCores}C/${p.cpu.logicalCores}T)`,
      `• **Motherboard:** ${p.motherboard.manufacturer} ${p.motherboard.product} (BIOS ${p.motherboard.biosVersion})`,
      `• **GPU:** ${gpu ? `${gpu.name} (${gpu.vramGb.toFixed(0)} GB VRAM)` : "Integrada"}`,
      `• **RAM:** ${p.ram.totalGb.toFixed(0)} GB ${p.ram.memoryType} @ ${p.ram.configuredSpeedMhz} MT/s (${p.ram.channelMode})`,
      `• **Monitor:** ${mon ? `${mon.width}x${mon.height} @ ${mon.currentHz}Hz` : "N/D"}`,
      `• **OS:** ${p.os.osVersion} · Plan: ${p.powerAndGaming.activePlanName}`,
    ];
    if (includeBenchmark && latestBench) {
      const benchCpu = latestBench.cpuScore ?? latestBench.cpuMultiScore;
      lines.push(
        latestBench.ramScore
          ? `• **Benchmark Hardware:** ${latestBench.overallScore.toLocaleString()} pts (${latestBench.tierLabel}) · CPU ${benchCpu} · GPU ${latestBench.gpuScore} · RAM ${latestBench.ramScore} · SSD ${latestBench.ssdScore}`
          : `• **Benchmark Express:** ${latestBench.overallScore.toLocaleString()} pts (${latestBench.tierLabel}) · CPU ${benchCpu} · GPU ${latestBench.gpuScore} · SSD ${latestBench.ssdSeqReadMbps.toFixed(0)} MB/s`
      );
    }
    await navigator.clipboard.writeText(lines.join("\n"));
    setCopiedText(true);
    setTimeout(() => setCopiedText(false), 2500);
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
      <div className="glass-panel rounded-2xl max-w-4xl w-full p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <Share2 className="w-5 h-5 text-cyan-400" />
            <h2 className="text-base font-bold text-white">
              Tarjeta de Specs para Discord (1280×760)
            </h2>
          </div>

          <div className="flex items-center gap-2">
            <div className="flex items-center gap-1.5 bg-white/5 px-2.5 py-1 rounded-full border border-white/10">
              {SKINS.map((s) => (
                <button
                  key={s.id}
                  onClick={() => setPreviewSkin(s.id)}
                  title={`Preview ${s.name}`}
                  className={`w-4 h-4 rounded-full border cursor-pointer transition-transform ${
                    previewSkin === s.id
                      ? "border-white scale-115"
                      : "border-white/20 opacity-70 hover:opacity-100"
                  }`}
                  style={{
                    background: `linear-gradient(135deg, ${s.swatchPrimary}, ${s.swatchSecondary})`,
                  }}
                />
              ))}
            </div>
            <button
              onClick={onClose}
              className="p-1.5 rounded-lg hover:bg-white/10 text-zinc-400 hover:text-white cursor-pointer"
            >
              <X className="w-5 h-5" />
            </button>
          </div>
        </div>

        <div className="rounded-xl overflow-hidden border border-white/10 bg-[#080b12]">
          <canvas ref={canvasRef} className="w-full h-auto block" />
        </div>

        {errorMsg && (
          <p className="text-xs text-amber-300 bg-amber-500/10 border border-amber-500/25 rounded-lg px-3 py-2">
            {errorMsg}
          </p>
        )}

        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-3 text-xs text-zinc-300">
            {latestBench && (
              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={includeBenchmark}
                  onChange={(e) => setIncludeBenchmark(e.target.checked)}
                  className="accent-cyan-400"
                />
                <Gauge className="w-3.5 h-3.5 text-cyan-400" />
                Incluir Benchmark Express
              </label>
            )}
            <label className="flex items-center gap-1.5 cursor-pointer">
              <input
                type="checkbox"
                checked={privacyMode}
                onChange={(e) => setPrivacyMode(e.target.checked)}
                className="accent-cyan-400"
              />
              <EyeOff className="w-3.5 h-3.5 text-zinc-400" />
              Modo Privacidad (archivo genérico)
            </label>
          </div>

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
    </div>
  );
}

import { memo, useId, useMemo, useRef, useState } from "react";

export interface ChartSeries {
  label: string;
  color: string;
  values: (number | null)[];
  unit?: string;
}

interface InteractiveChartProps {
  series: ChartSeries[];
  height?: number;
  minY?: number;
  maxY?: number;
  unit?: string;
  warnThreshold?: number;
  critThreshold?: number;
  xLabels?: string[];
  emptyText?: string;
  highlightNullPoints?: boolean;
}

export const InteractiveChart = memo(function InteractiveChart({
  series,
  height = 152,
  minY,
  maxY,
  unit = "",
  warnThreshold,
  critThreshold,
  xLabels,
  emptyText = "Recolectando datos en vivo...",
  highlightNullPoints = false,
}: InteractiveChartProps) {
  const gradId = useId().replace(/:/g, "");
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  const W = 680;
  const H = height;
  const padX = 10;
  const padY = 12;
  const plotW = W - padX * 2;
  const plotH = H - padY * 2;

  // Compute heavy geometry only when data/bounds change, never on mouse hover ticks.
  const geometry = useMemo(() => {
    let maxLen = 0;
    let rawMin = Infinity;
    let rawMax = -Infinity;

    for (const s of series) {
      if (s.values.length > maxLen) maxLen = s.values.length;
      for (const v of s.values) {
        if (v !== null && Number.isFinite(v)) {
          if (v < rawMin) rawMin = v;
          if (v > rawMax) rawMax = v;
        }
      }
    }

    if (maxLen < 2) return null;

    if (warnThreshold !== undefined) {
      if (warnThreshold < rawMin) rawMin = warnThreshold;
      if (warnThreshold > rawMax) rawMax = warnThreshold;
    }
    if (critThreshold !== undefined) {
      if (critThreshold < rawMin) rawMin = critThreshold;
      if (critThreshold > rawMax) rawMax = critThreshold;
    }

    if (!Number.isFinite(rawMin)) rawMin = 0;
    if (!Number.isFinite(rawMax)) rawMax = 100;

    const yMin = minY !== undefined ? minY : Math.max(0, Math.floor(rawMin * 0.85));
    const yMax = maxY !== undefined ? maxY : Math.max(yMin + 10, Math.ceil(rawMax * 1.15));
    const ySpan = Math.max(1, yMax - yMin);

    const xDenom = Math.max(1, maxLen - 1);
    const toX = (i: number) => padX + (i / xDenom) * plotW;
    const toY = (v: number) => {
      const clamped = Math.min(yMax, Math.max(yMin, v));
      return padY + plotH - ((clamped - yMin) / ySpan) * plotH;
    };

    const gridTicks = [0, 0.33, 0.66, 1].map((t) => Math.round(yMin + t * ySpan));

    const primary = series[0];
    let areaPoints = "";
    if (primary) {
      const coords: string[] = [];
      let firstX = "";
      let lastX = "";
      for (let i = 0; i < primary.values.length; i++) {
        const val = primary.values[i];
        if (val !== null) {
          const xStr = toX(i).toFixed(1);
          if (!firstX) firstX = xStr;
          lastX = xStr;
          coords.push(`${xStr},${toY(val).toFixed(1)}`);
        }
      }
      if (coords.length >= 2) {
        areaPoints = `${firstX},${(H - padY).toFixed(1)} ${coords.join(" ")} ${lastX},${(H - padY).toFixed(1)}`;
      }
    }

    const seriesPlots = series.map((s) => {
      const ptsArr: string[] = [];
      let lastVal: number | null = null;
      for (let i = 0; i < s.values.length; i++) {
        const v = s.values[i];
        if (v !== null) {
          ptsArr.push(`${toX(i).toFixed(1)},${toY(v).toFixed(1)}`);
          lastVal = v;
        }
      }
      return {
        label: s.label,
        color: s.color,
        unit: s.unit,
        pts: ptsArr.join(" "),
        lastVal,
        values: s.values,
      };
    });

    return {
      maxLen,
      yMin,
      yMax,
      gridTicks,
      areaPoints,
      seriesPlots,
      xDenom,
      ySpan,
    };
  }, [series, H, plotW, plotH, minY, maxY, warnThreshold, critThreshold]);

  if (!geometry) {
    return (
      <div className="h-36 flex items-center justify-center text-xs text-zinc-500 border border-dashed border-white/10 rounded-xl">
        {emptyText}
      </div>
    );
  }

  const { maxLen, yMin, yMax, gridTicks, areaPoints, seriesPlots, xDenom, ySpan } =
    geometry;
  const toX = (i: number) => padX + (i / xDenom) * plotW;
  const toY = (v: number) => {
    const clamped = Math.min(yMax, Math.max(yMin, v));
    return padY + plotH - ((clamped - yMin) / ySpan) * plotH;
  };
  const primary = seriesPlots[0];

  const handleMouseMove = (e: React.MouseEvent<SVGSVGElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    if (rect.width <= 0) return;
    const relX = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    const idx = Math.round(relX * (maxLen - 1));
    setHoverIdx(Math.max(0, Math.min(maxLen - 1, idx)));
  };

  const safeHoverIdx = hoverIdx !== null && hoverIdx < maxLen ? hoverIdx : null;

  return (
    <div ref={containerRef} className="space-y-2.5 relative select-none">
      <div className="relative">
        <svg
          viewBox={`0 0 ${W} ${H}`}
          className="w-full overflow-visible cursor-crosshair"
          style={{ height }}
          onMouseMove={handleMouseMove}
          onMouseLeave={() => setHoverIdx(null)}
        >
          <defs>
            {primary && (
              <linearGradient id={`area-${gradId}`} x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor={primary.color} stopOpacity="0.28" />
                <stop offset="100%" stopColor={primary.color} stopOpacity="0.01" />
              </linearGradient>
            )}
          </defs>

          {gridTicks.map((tick, idx) => {
            const y = toY(tick);
            return (
              <g key={`${tick}-${idx}`}>
                <line
                  x1={padX}
                  y1={y}
                  x2={W - padX}
                  y2={y}
                  stroke="rgba(255,255,255,0.06)"
                  strokeDasharray="4 4"
                />
                <text x={padX + 2} y={y - 3} fill="#71717a" fontSize="10">
                  {tick}
                  {unit}
                </text>
              </g>
            );
          })}

          {warnThreshold !== undefined && warnThreshold >= yMin && warnThreshold <= yMax && (
            <line
              x1={padX}
              y1={toY(warnThreshold)}
              x2={W - padX}
              y2={toY(warnThreshold)}
              stroke="rgba(251, 191, 36, 0.35)"
              strokeDasharray="5 4"
              strokeWidth="1.2"
            />
          )}

          {critThreshold !== undefined && critThreshold >= yMin && critThreshold <= yMax && (
            <line
              x1={padX}
              y1={toY(critThreshold)}
              x2={W - padX}
              y2={toY(critThreshold)}
              stroke="rgba(251, 113, 133, 0.45)"
              strokeDasharray="5 4"
              strokeWidth="1.2"
            />
          )}

          {areaPoints && (
            <polygon points={areaPoints} fill={`url(#area-${gradId})`} />
          )}

          {seriesPlots.map((s) => {
            if (!s.pts) return null;

            return (
              <g key={s.label}>
                <polyline
                  fill="none"
                  stroke={s.color}
                  strokeWidth="2.4"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  points={s.pts}
                />
                {highlightNullPoints &&
                  s.values.map((v, idx) =>
                    v === null ? (
                      <circle
                        key={`loss-${idx}`}
                        cx={toX(idx)}
                        cy={H - padY}
                        r={4.5}
                        fill="#fb7185"
                      />
                    ) : null
                  )}
              </g>
            );
          })}

          {safeHoverIdx !== null && (
            <g>
              <line
                x1={toX(safeHoverIdx)}
                y1={padY}
                x2={toX(safeHoverIdx)}
                y2={H - padY}
                stroke="rgba(255,255,255,0.28)"
                strokeWidth="1"
              />
              {series.map((s) => {
                const v = s.values[safeHoverIdx];
                if (v === null || v === undefined) return null;
                return (
                  <circle
                    key={`hover-${s.label}`}
                    cx={toX(safeHoverIdx)}
                    cy={toY(v)}
                    r={4}
                    fill={s.color}
                    stroke="#090c12"
                    strokeWidth="2"
                  />
                );
              })}
            </g>
          )}
        </svg>

        {safeHoverIdx !== null && (
          <div
            className="pointer-events-none absolute top-1 z-10 rounded-xl bg-[#070a11]/95 border border-white/15 px-3 py-2 text-[11px] shadow-xl backdrop-blur-md space-y-1"
            style={{
              left:
                safeHoverIdx > maxLen * 0.62
                  ? undefined
                  : `${Math.min(72, Math.max(4, (safeHoverIdx / Math.max(1, maxLen - 1)) * 100))}%`,
              right:
                safeHoverIdx > maxLen * 0.62
                  ? `${Math.min(72, Math.max(4, (1 - safeHoverIdx / Math.max(1, maxLen - 1)) * 100))}%`
                  : undefined,
            }}
          >
            <div className="text-zinc-400 font-mono text-[10px]">
              {xLabels?.[safeHoverIdx] ?? `Muestra #${safeHoverIdx + 1}`}
            </div>
            {series.map((s) => {
              const val = s.values[safeHoverIdx];
              return (
                <div key={s.label} className="flex items-center justify-between gap-3">
                  <span className="flex items-center gap-1.5 text-zinc-200">
                    <span
                      className="w-2 h-2 rounded-full"
                      style={{ backgroundColor: s.color }}
                    />
                    {s.label}
                  </span>
                  <strong className="font-mono text-white">
                    {val === null || val === undefined
                      ? "Pérdida"
                      : `${val.toFixed(1)}${s.unit ?? unit}`}
                  </strong>
                </div>
              );
            })}
          </div>
        )}
      </div>

      <div className="flex flex-wrap gap-4 text-[11px] text-zinc-300">
        {seriesPlots.map((s) => (
          <span key={s.label} className="flex items-center gap-1.5">
            <span
              className="w-2.5 h-2.5 rounded-full inline-block"
              style={{ backgroundColor: s.color }}
            />
            {s.label}
            {s.lastVal !== null
              ? ` (${s.lastVal.toFixed(1)}${s.unit ?? unit})`
              : ""}
          </span>
        ))}
      </div>
    </div>
  );
});

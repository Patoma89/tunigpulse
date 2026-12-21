export type SkinId = "cyan" | "crimson" | "matrix" | "blurple" | "oled";

export interface SkinCanvasTheme {
  bgStart: string;
  bgMid: string;
  bgEnd: string;
  glow1: string;
  glow2: string;
  brandColor: string;
  boxAccents: [string, string, string, string];
}

export interface SkinDefinition {
  id: SkinId;
  name: string;
  shortName: string;
  swatchPrimary: string;
  swatchSecondary: string;
  canvasTheme: SkinCanvasTheme;
}

export const SKIN_STORAGE_KEY = "tunigpulse_skin";

export const SKINS: SkinDefinition[] = [
  {
    id: "cyan",
    name: "Pulse Cyan",
    shortName: "Cyan",
    swatchPrimary: "#22d3ee",
    swatchSecondary: "#10b981",
    canvasTheme: {
      bgStart: "#080b12",
      bgMid: "#0d1322",
      bgEnd: "#091318",
      glow1: "rgba(6, 182, 212, 0.22)",
      glow2: "rgba(16, 185, 129, 0.18)",
      brandColor: "#22d3ee",
      boxAccents: ["#22d3ee", "#34d399", "#38bdf8", "#a78bfa"],
    },
  },
  {
    id: "crimson",
    name: "Crimson ROG",
    shortName: "Crimson",
    swatchPrimary: "#fb7185",
    swatchSecondary: "#f97316",
    canvasTheme: {
      bgStart: "#10080b",
      bgMid: "#190c12",
      bgEnd: "#14090c",
      glow1: "rgba(244, 63, 94, 0.24)",
      glow2: "rgba(249, 115, 22, 0.18)",
      brandColor: "#fb7185",
      boxAccents: ["#fb7185", "#fb923c", "#f43f5e", "#facc15"],
    },
  },
  {
    id: "matrix",
    name: "Neon Matrix",
    shortName: "Matrix",
    swatchPrimary: "#4ade80",
    swatchSecondary: "#10b981",
    canvasTheme: {
      bgStart: "#050d08",
      bgMid: "#08160d",
      bgEnd: "#050f09",
      glow1: "rgba(34, 197, 94, 0.24)",
      glow2: "rgba(16, 185, 129, 0.16)",
      brandColor: "#4ade80",
      boxAccents: ["#4ade80", "#34d399", "#86efac", "#2dd4bf"],
    },
  },
  {
    id: "blurple",
    name: "Discord Blurple",
    shortName: "Blurple",
    swatchPrimary: "#818cf8",
    swatchSecondary: "#c084fc",
    canvasTheme: {
      bgStart: "#0a0b16",
      bgMid: "#121428",
      bgEnd: "#140f24",
      glow1: "rgba(99, 102, 241, 0.26)",
      glow2: "rgba(192, 132, 252, 0.18)",
      brandColor: "#818cf8",
      boxAccents: ["#818cf8", "#c084fc", "#60a5fa", "#f472b6"],
    },
  },
  {
    id: "oled",
    name: "Stealth OLED",
    shortName: "OLED",
    swatchPrimary: "#e4e4e7",
    swatchSecondary: "#71717a",
    canvasTheme: {
      bgStart: "#000000",
      bgMid: "#09090b",
      bgEnd: "#030305",
      glow1: "rgba(255, 255, 255, 0.10)",
      glow2: "rgba(161, 161, 170, 0.08)",
      brandColor: "#f4f4f5",
      boxAccents: ["#f4f4f5", "#d4d4d8", "#a1a1aa", "#e4e4e7"],
    },
  },
];

const SKIN_BY_ID = new Map<SkinId, SkinDefinition>(
  SKINS.map((s) => [s.id, s])
);
let cachedSkin: SkinId | null = null;

export function getSkinById(id: SkinId): SkinDefinition {
  return SKIN_BY_ID.get(id) ?? SKINS[0];
}

export function getInitialSkin(): SkinId {
  if (cachedSkin) return cachedSkin;
  try {
    const saved = localStorage.getItem(SKIN_STORAGE_KEY) as SkinId | null;
    if (saved && SKIN_BY_ID.has(saved)) {
      cachedSkin = saved;
      return saved;
    }
  } catch {
    // Ignore storage errors
  }
  cachedSkin = "cyan";
  return cachedSkin;
}

export function applySkinToDocument(skinId: SkinId): void {
  cachedSkin = skinId;
  document.documentElement.dataset.skin = skinId;
  try {
    localStorage.setItem(SKIN_STORAGE_KEY, skinId);
  } catch {
    // Ignore storage errors
  }
}

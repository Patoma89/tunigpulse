import { lazy } from "react";
import type { NavTabId } from "../types/system";

type ModalKind = "discord" | "support" | "update";

const loadHardwareProView = () => import("../components/HardwareProView");
const loadProLabView = () => import("../components/ProLabView");
const loadThermalsView = () => import("../components/ThermalsView");
const loadBenchmarkView = () => import("../components/BenchmarkView");
const loadCleanerView = () => import("../components/CleanerView");
const loadTweaksView = () => import("../components/TweaksView");
const loadGamingView = () => import("../components/GamingView");
const loadNetworkView = () => import("../components/NetworkView");
const loadDebloatView = () => import("../components/DebloatView");
const loadMaintenanceView = () => import("../components/MaintenanceView");
const loadSecurityView = () => import("../components/SecurityView");

const loadDiscordCardModal = () => import("../components/DiscordCardModal");
const loadSupportReportModal = () => import("../components/SupportReportModal");
const loadUpdateModal = () => import("../components/UpdateModal");

const TAB_LOADERS: Partial<Record<NavTabId, () => Promise<unknown>>> = {
  hardware: loadHardwareProView,
  prolab: loadProLabView,
  thermals: loadThermalsView,
  benchmark: loadBenchmarkView,
  cleaner: loadCleanerView,
  tweaks: loadTweaksView,
  gaming: loadGamingView,
  network: loadNetworkView,
  debloat: loadDebloatView,
  maintenance: loadMaintenanceView,
  security: loadSecurityView,
};

const MODAL_LOADERS: Record<ModalKind, () => Promise<unknown>> = {
  discord: loadDiscordCardModal,
  support: loadSupportReportModal,
  update: loadUpdateModal,
};

export function preloadTab(tab: NavTabId): void {
  const loader = TAB_LOADERS[tab];
  if (loader) {
    void loader();
  }
}

export function preloadModal(kind: ModalKind): void {
  void MODAL_LOADERS[kind]();
}

export const LazyHardwareProView = lazy(() =>
  loadHardwareProView().then((m) => ({ default: m.HardwareProView }))
);
export const LazyProLabView = lazy(() =>
  loadProLabView().then((m) => ({ default: m.ProLabView }))
);
export const LazyThermalsView = lazy(() =>
  loadThermalsView().then((m) => ({ default: m.ThermalsView }))
);
export const LazyBenchmarkView = lazy(() =>
  loadBenchmarkView().then((m) => ({ default: m.BenchmarkView }))
);
export const LazyCleanerView = lazy(() =>
  loadCleanerView().then((m) => ({ default: m.CleanerView }))
);
export const LazyTweaksView = lazy(() =>
  loadTweaksView().then((m) => ({ default: m.TweaksView }))
);
export const LazyGamingView = lazy(() =>
  loadGamingView().then((m) => ({ default: m.GamingView }))
);
export const LazyNetworkView = lazy(() =>
  loadNetworkView().then((m) => ({ default: m.NetworkView }))
);
export const LazyDebloatView = lazy(() =>
  loadDebloatView().then((m) => ({ default: m.DebloatView }))
);
export const LazyMaintenanceView = lazy(() =>
  loadMaintenanceView().then((m) => ({ default: m.MaintenanceView }))
);
export const LazySecurityView = lazy(() =>
  loadSecurityView().then((m) => ({ default: m.SecurityView }))
);

export const LazyDiscordCardModal = lazy(() =>
  loadDiscordCardModal().then((m) => ({ default: m.DiscordCardModal }))
);
export const LazySupportReportModal = lazy(() =>
  loadSupportReportModal().then((m) => ({ default: m.SupportReportModal }))
);
export const LazyUpdateModal = lazy(() =>
  loadUpdateModal().then((m) => ({ default: m.UpdateModal }))
);

import { memo, useCallback, useEffect, useState } from "react";
import { fetchLiveTelemetry } from "../lib/tauri";
import type { LiveTelemetry, SystemProfile } from "../types/system";
import { ProcessRadarCard } from "./ProcessRadarCard";
import { TelemetryStrip } from "./TelemetryStrip";

interface DashboardLiveSectionProps {
  profile: SystemProfile | null;
}

export const DashboardLiveSection = memo(function DashboardLiveSection({
  profile,
}: DashboardLiveSectionProps) {
  const [telemetry, setTelemetry] = useState<LiveTelemetry | null>(null);
  const [cpuHistory, setCpuHistory] = useState<number[]>([]);

  useEffect(() => {
    let mounted = true;
    let inFlight = false;

    const poll = async () => {
      if (inFlight) return;
      inFlight = true;
      try {
        const snap = await fetchLiveTelemetry();
        if (!mounted) return;
        setTelemetry(snap);
        setCpuHistory((prev) => [...prev.slice(-29), snap.cpuUsagePercent]);
      } catch {
        // Ignore transient telemetry errors
      } finally {
        inFlight = false;
      }
    };

    void poll();
    const timer = setInterval(() => {
      void poll();
    }, 1500);

    return () => {
      mounted = false;
      clearInterval(timer);
    };
  }, []);

  const handleProcessClosed = useCallback(() => {
    void fetchLiveTelemetry()
      .then(setTelemetry)
      .catch(() => {});
  }, []);

  return (
    <>
      <TelemetryStrip
        telemetry={telemetry}
        cpuHistory={cpuHistory}
        profile={profile}
      />
      <ProcessRadarCard
        processes={telemetry?.topProcesses ?? []}
        onProcessClosed={handleProcessClosed}
      />
    </>
  );
});

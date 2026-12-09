import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { api, type FrameTiming } from "../../api";
import type { FrameWhy } from "../../bindings/FrameWhy";
import { qk } from "../../data";
import type { Key } from "../../i18n";

export const FRAME_TIMING_STATE: Record<FrameTiming, ["ok" | "neutral" | "warn", "dot" | "ring" | "triangle", Key]> = {
  on: ["ok", "dot", "settings.frameTimingOn"],
  idle: ["neutral", "ring", "settings.frameTimingIdle"],
  needsAccess: ["warn", "triangle", "settings.frameTimingNeedsAccess"],
  signOut: ["warn", "triangle", "settings.frameTimingSignOut"],
  failed: ["warn", "triangle", "settings.frameTimingFailed"],
};

export const FRAME_WHY: Record<Exclude<FrameWhy, "ok">, Key> = {
  noAccess: "tuner.why.noAccess",
  off: "tuner.why.off",
  noDxgi: "tuner.why.noDxgi",
  minimized: "tuner.why.minimized",
  loading: "tuner.why.loading",
  hung: "tuner.why.hung",
};

export function useFrameTimingAllow(fail: (e: unknown) => void) {
  const qc = useQueryClient();
  const [busy, setBusy] = useState(false);
  const allow = () => {
    if (busy) return;
    setBusy(true);
    api
      .frameTimingAllow()
      .then((st) => {
        qc.setQueryData(qk.frameTiming, st);
        void qc.invalidateQueries({ queryKey: qk.tuner });
      }, fail)
      .finally(() => setBusy(false));
  };
  return { busy, allow };
}

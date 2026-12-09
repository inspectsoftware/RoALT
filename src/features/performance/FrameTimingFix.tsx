import type { FrameTiming } from "../../api";
import type { FrameWhy } from "../../bindings/FrameWhy";
import { useSetSettings, useSettings } from "../../data";
import { t } from "../../i18n";
import { Button } from "../../ui/Button";
import { toastError } from "../../ui/Toast";
import { jumpTo } from "../settings/jumpTo";
import { FRAME_WHY, useFrameTimingAllow } from "./frameTiming";

export function FrameTimingFix({ why, timing }: { why: Exclude<FrameWhy, "ok">; timing: FrameTiming }) {
  const on = useSettings().data?.frameTiming;
  const setSettings = useSetSettings();
  const { busy, allow } = useFrameTimingAllow(toastError);
  const fix = why === "noAccess" && timing === "needsAccess" ? (
    <Button size="sm" busy={busy} aria-disabled={busy || undefined} aria-description={t("settings.adminRights")} onClick={allow}>
      {t(busy ? "settings.waitingWindows" : "settings.frameTimingAllow")}
    </Button>
  ) : why === "noAccess" && timing === "signOut" ? (
    <span className="text-fg-3">{t("settings.frameTimingSignOut")}</span>
  ) : why === "off" && on === false ? (
    <Button size="sm" onClick={() => setSettings.mutate({ frameTiming: true })}>{t("launch.multi.turnOn")}</Button>
  ) : why === "off" && timing === "failed" ? (
    <span className="text-fg-3">{t("settings.frameTimingFailed")}</span>
  ) : why === "noDxgi" ? (
    <Button size="sm" variant="ghost" onClick={() => jumpTo("lighterRendering")}>{t("settings.lighterRendering")}</Button>
  ) : null;
  return (
    <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] text-fg-2">
      <span>{t(FRAME_WHY[why])}</span>
      {fix}
    </p>
  );
}

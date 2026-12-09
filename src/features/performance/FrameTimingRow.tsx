import { useQuery } from "@tanstack/react-query";
import { api, type FrameTiming } from "../../api";
import { qk, useSettings } from "../../data";
import { t } from "../../i18n";
import { Button } from "../../ui/Button";
import { Morph, Swap } from "../../ui/motion";
import { TONE_COLOR } from "../../ui/Status";
import { AutoControl } from "../settings/kit/AutoControl";
import { useRow } from "../settings/kit/rowError";
import { SettingRow } from "../settings/kit/SettingRow";
import { FRAME_TIMING_STATE, useFrameTimingAllow } from "./frameTiming";

function State({ status }: { status: FrameTiming }) {
  const [tone, shape, text] = FRAME_TIMING_STATE[status];
  return (
    <Swap k={status}>
      <span className="set-net" style={{ color: TONE_COLOR[tone] }}>
        <span aria-hidden="true" className="status-mark" data-shape={shape} />
        <span className="text-fg-2">{t(text)}</span>
      </span>
    </Swap>
  );
}

function Controls({ status }: { status?: FrameTiming }) {
  const row = useRow();
  const { busy, allow } = useFrameTimingAllow(row.fail);
  return (
    <span className="flex items-center justify-end">
      <Morph>
        {status === "needsAccess" && row.ctx.s.frameTiming && (
          <Button size="md" className="me-3" busy={busy} aria-disabled={busy || undefined} aria-description={t("settings.adminRights")} onClick={() => {
            if (busy) return;
            row.setError(null);
            allow();
          }}>
            <Swap k={busy ? "busy" : "allow"}>{t(busy ? "settings.waitingWindows" : "settings.frameTimingAllow")}</Swap>
          </Button>
        )}
      </Morph>
      <AutoControl />
    </span>
  );
}

export function FrameTimingRow() {
  const on = useSettings().data?.frameTiming;
  const status = useQuery({ queryKey: qk.frameTiming, queryFn: api.frameTimingStatus, staleTime: 0, refetchInterval: on ? 5000 : false });
  return (
    <SettingRow id="frameTiming" detail={on && <div role="status">{status.data && <State status={status.data} />}</div>}>
      <Controls status={status.data} />
    </SettingRow>
  );
}

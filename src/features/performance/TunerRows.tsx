import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { api } from "../../api";
import type { LaunchPick } from "../../bindings/LaunchPick";
import { qk, useSettings, useTunerPick } from "../../data";
import { t } from "../../i18n";
import { Button } from "../../ui/Button";
import { ConfirmDialog } from "../../ui/Dialog";
import { PickList } from "../dashboard/home/TunerPicks";
import { useRow } from "../settings/kit/rowError";
import { SettingRow } from "../settings/kit/SettingRow";

function Forget() {
  const row = useRow();
  const qc = useQueryClient();
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const forget = () => {
    setBusy(true);
    row.setError(null);
    row.setResult(null);
    api
      .tunerForget()
      .then(() => {
        row.setResult(t("settings.tunerForgot"));
        void qc.invalidateQueries({ queryKey: qk.tuner });
      }, row.fail)
      .finally(() => {
        setBusy(false);
        setAsking(false);
      });
  };
  return (
    <>
      <Button size="md" aria-haspopup="dialog" aria-describedby={row.describedBy} onClick={() => setAsking(true)}>
        {t("settings.tunerForgetButton")}
      </Button>
      <ConfirmDialog
        open={asking}
        onClose={() => setAsking(false)}
        onConfirm={forget}
        busy={busy}
        title={t("settings.tunerForgetTitle")}
        text={t("settings.tunerForgetText")}
        confirmLabel={t("settings.tunerForgetConfirm")}
      />
    </>
  );
}

export function TunerForgetRow() {
  return (
    <SettingRow id="tunerForget">
      <Forget />
    </SettingRow>
  );
}

function Picks({ picks }: { picks: readonly LaunchPick[] }) {
  const row = useRow();
  return (
    <div className="pt-2.5">
      <PickList picks={picks} onError={row.fail} />
    </div>
  );
}

export function TunerPicksRow() {
  const picks = useTunerPick((s) => s.picks).data ?? [];
  return <SettingRow id="tunerPicks" detail={picks.length === 0 && t("settings.tunerPicksNone")} below={picks.length > 0 && <Picks picks={picks} />} />;
}

export function WithTunerRow({ id }: { id: "fairCap" | "loadShield" }) {
  const tuned = useSettings().data?.tuner.mode !== "off";
  return <SettingRow id={id} detail={tuned && t("settings.withTuner")} />;
}

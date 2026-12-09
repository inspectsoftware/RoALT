import { useId, useMemo, useState } from "react";
import type { RampPlan } from "../../../bindings/RampPlan";
import type { RampTarget } from "../../../bindings/RampTarget";
import type { TunerStatus } from "../../../bindings/TunerStatus";
import { useAccounts, useGpuAdapters, useGroups, useInstances, useRobloxClient, useSettings } from "../../../data";
import { fmtList, t } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { Segmented } from "../../../ui/controls";
import { Dialog } from "../../../ui/Dialog";
import { Checkbox, Select } from "../../../ui/Field";
import { accountName } from "../../accounts/shared";
import { AccountPicker } from "../../launch/AccountPicker";
import { isLive } from "../../launch/Running";
import { checkBlock, rampBlock, rampKnobs, type Line } from "./decisionText";

const say = (l: Line) => t(l.key, l.params);
const ANY_GROUP = "";

function Limit({ status, onRamp }: { status: Pick<TunerStatus, "phase" | "cpuOnly">; onRamp: (plan: RampPlan) => void }) {
  const blockId = useId();
  const accounts = useAccounts().data;
  const instances = useInstances().data;
  const groups = useGroups().data ?? [];
  const settings = useSettings().data;
  const cards = useGpuAdapters().data?.length ?? 0;
  const bootstrapper = useRobloxClient().data?.bootstrapper ?? false;
  const [picked, setPicked] = useState<number[]>([]);
  const [group, setGroup] = useState(ANY_GROUP);
  const [target, setTarget] = useState<RampTarget>("server");
  const [alternate, setAlternate] = useState(false);
  const [closeLast, setCloseLast] = useState(true);
  const alts = useMemo(() => {
    const live = new Set((instances ?? []).filter(isLive).map((i) => i.accountId));
    return (accounts ?? []).filter((a) => !a.main && !live.has(a.id));
  }, [accounts, instances]);
  const order = picked.filter((id) => alts.some((a) => a.id === id));
  const knobs = settings ? rampKnobs(settings.fpsCap, settings.gpu, cards, bootstrapper) : null;
  const block = rampBlock(status) ?? (order.length === 0 ? "tuner.block.pick" : null);
  const pickGroup = (id: string) => {
    setGroup(id);
    if (id !== ANY_GROUP) setPicked(alts.filter((a) => a.groupIds.includes(Number(id))).map((a) => a.id));
  };
  const names = order.map((id) => alts.find((a) => a.id === id)).filter((a) => a !== undefined).map(accountName);
  return (
    <section className="flex flex-col gap-2">
      <h3 className="section-title">{t("tuner.sheet.limit")}</h3>
      <p className="text-fg-2">{t("tuner.sheet.limitText")}</p>
      {groups.length > 0 && (
        <Select
          aria-label={t("tuner.sheet.group")}
          value={group}
          onChange={pickGroup}
          options={[{ value: ANY_GROUP, label: t("tuner.sheet.group") }, ...groups.map((g) => ({ value: String(g.id), label: g.name }))]}
        />
      )}
      <AccountPicker variant="list" accounts={alts} picked={order} onPicked={(ids) => { setGroup(ANY_GROUP); setPicked(ids); }} label={t("tuner.sheet.accounts")} />
      {names.length > 0 && <p className="text-fg-2 text-[13px]">{t("tuner.sheet.order", { names: fmtList(names) })}</p>}
      <Segmented
        label={t("tuner.sheet.target")}
        value={target}
        options={[
          { value: "server", label: t("tuner.sheet.targetServer") },
          { value: "game", label: t("tuner.sheet.targetGame") },
        ]}
        onChange={setTarget}
      />
      {knobs?.free && <Checkbox checked={alternate} onChange={setAlternate} label={t(knobs.free)} />}
      {knobs && (knobs.cap || knobs.card) && <p className="text-fg-3 text-[12px]">{[knobs.cap, knobs.card].filter((l) => l !== null).map(say).join(" · ")}</p>}
      <Checkbox checked={closeLast} onChange={setCloseLast} label={t("tuner.sheet.closeLast")} />
      <ul className="text-fg-3 text-[12px] list-disc ps-4">
        <li>{t("tuner.sheet.time")}</li>
        <li>{t("tuner.sheet.checkSpot")}</li>
        <li>{t("tuner.sheet.auto")}</li>
        <li>{t("tuner.sheet.othersStay")}</li>
      </ul>
      <Button
        variant="primary"
        size="md"
        className="self-start mt-1"
        disabled={block !== null}
        aria-describedby={block ? blockId : undefined}
        onClick={() => onRamp({ accountIds: order, target, alternate: alternate && knobs?.free != null, closeLast })}
      >
        {t("tuner.sheet.limitStart")}
      </Button>
      {block && <p id={blockId} className="text-fg-3 text-[12px]">{t(block)}</p>}
    </section>
  );
}

export function TuneSheet({ open, status, onClose, onCheck, onRamp }: {
  open: boolean;
  status: Pick<TunerStatus, "phase" | "cpuOnly">;
  onClose: () => void;
  onCheck: () => void;
  onRamp: (plan: RampPlan) => void;
}) {
  const blockId = useId();
  const block = checkBlock(status);
  return (
    <Dialog open={open} onClose={onClose} title={t("tuner.tuneNow")} width={460}>
      <div className="dlg-body scroll flex flex-col gap-5 max-h-[70vh]">
        <section className="flex flex-col gap-1.5">
          <h3 className="section-title">{t("tuner.sheet.check")}</h3>
          <p className="text-fg-2">{t("tuner.sheet.checkText")}</p>
          <p className="text-fg-3 text-[12px]">{t("tuner.sheet.checkSpot")}</p>
          <Button
            variant="primary"
            size="md"
            className="self-start mt-1"
            disabled={block !== null}
            aria-describedby={block ? blockId : undefined}
            data-autofocus={block ? undefined : true}
            onClick={onCheck}
          >
            {t("tuner.sheet.checkStart")}
          </Button>
          {block && <p id={blockId} className="text-fg-3 text-[12px]">{t(block)}</p>}
        </section>
        {open && <Limit status={status} onRamp={onRamp} />}
      </div>
      <div className="dlg-foot">
        <Button onClick={onClose} data-autofocus={block ? true : undefined}>{t("common.close")}</Button>
      </div>
    </Dialog>
  );
}

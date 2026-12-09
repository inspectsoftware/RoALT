import { useRef, type MouseEvent } from "react";
import { api } from "../../../api";
import type { TunerStatus } from "../../../bindings/TunerStatus";
import { t } from "../../../i18n";
import { Button, IconButton } from "../../../ui/Button";
import { StatusPill } from "../../../ui/Status";
import { toastError } from "../../../ui/Toast";
import { Avatar } from "../../accounts/shared";
import { launchOne, useLaunchStep } from "../../launch/launchQueue";
import { STATES, uptime } from "../../launch/Running";
import { cardKeys, clientName, GameName } from "../ClientCard";
import { ClientPicture, statePill, usePicture } from "../ClientPicture";
import { FrameGraph } from "./FrameGraph";
import { StageReadout } from "./StageReadout";
import type { HomeClients } from "./useHomeClients";

export function MainStage({ card, status, compact, onCompact }: {
  card: ReturnType<HomeClients["card"]>;
  status: TunerStatus | undefined;
  compact: boolean;
  onCompact: (on: boolean) => void;
}) {
  const { inst: i, account: a, menuOpen, actions, closing, fps, now } = card;
  const covered = useRef(false);
  const pic = usePicture(i.id, fps, covered);
  covered.current = menuOpen;
  const step = useLaunchStep();
  const pill = statePill(i, closing, pic);
  const hidden = pic.status === "minimized";
  const noWindow = pic.status === "noWindow" || (pic.status === null && i.state === "starting");
  const name = clientName(i, a);
  const again = i.state === "disconnected" && !i.relaunching && a ? a : null;
  const main = status?.main?.instanceId === i.id ? status.main : null;
  const held = status?.phase === "mainHeld";
  const why = held ? null : main && main.frameWhy !== "ok" ? main.frameWhy : status?.cpuOnly ?? null;
  const show = () => api.instanceShow(i.id, "focus").catch(toastError);
  const minimize = () => api.instanceShow(i.id, hidden ? "restore" : "minimize").catch(toastError);
  const menuFrom = (e: MouseEvent<HTMLElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    actions.menu({ inst: i, hidden, x: r.right, y: r.top - 8, from: e.currentTarget, beside: r.left });
  };

  return (
    <section
      role="group"
      tabIndex={0}
      aria-label={t("dashboard.cardLabel", { name, state: pill?.label ?? STATES[i.state][0] })}
      className="panel home-stage"
      data-compact={compact || undefined}
      {...cardKeys(i, hidden, actions.menu, show)}
    >
      <header className="stage-head">
        {a && <Avatar account={a} size={32} />}
        <div className="stage-who">
          <span className="stage-name">
            <span className="font-medium truncate">{name}</span>
            <span className="tag">{t("home.main")}</span>
          </span>
          <span className="flex gap-1 text-[13px] text-fg-2 min-w-0">
            <GameName placeId={i.placeId} />
            <span className="flex-none tabular-nums">· {uptime(i.startedAt, now)}</span>
          </span>
        </div>
        {pill && (
          <span data-tip={pill.tip}>
            <StatusPill tone={pill.tone} pulse={pill.pulse} label={pill.label} />
          </span>
        )}
        {i.appliedLimits.boost && <span className="tag" data-tip={t("dashboard.boostedHint")}>{t("dashboard.boosted")}</span>}
        <span className="stage-head-end">
          <IconButton icon="layoutSide" label={t("home.stageCompact")} aria-pressed={compact} onClick={() => onCompact(!compact)} />
          <Button size="md" icon="eye" disabled={noWindow} onClick={show}>{t("home.show")}</Button>
          {again ? (
            <Button size="md" icon="play" disabled={step !== null} onClick={() => void launchOne(again, i.target, i.fpsCap)}>{step ?? t("home.playAgain")}</Button>
          ) : (
            <Button size="md" icon={hidden ? "external" : "minimize"} disabled={noWindow} onClick={minimize}>
              {hidden ? t("dashboard.restore") : t("dashboard.minimize")}
            </Button>
          )}
          <IconButton icon="dots" label={t("home.moreFor", { name })} aria-haspopup="menu" aria-expanded={menuOpen} onClick={menuFrom} />
        </span>
      </header>
      {i.note && !(i.relaunching && i.state === "disconnected") && <p className="alert text-[13px]">{i.note}</p>}
      {i.state === "disconnected" && !i.note && i.advice && <p className="text-[13px] text-fg-2">{i.advice.what}</p>}
      <div className="stage-body">
        <ClientPicture pic={pic} onShow={() => void show()} />
        <div className="stage-side">
          <StageReadout main={main} why={why} held={held} timing={status?.frameTiming ?? "idle"} />
          <FrameGraph history={main?.history ?? []} cap={main?.cap ?? null} cpu={status?.cpuOnly != null} />
        </div>
      </div>
    </section>
  );
}

import { memo, useRef, useState, type KeyboardEvent, type MouseEvent } from "react";
import { useQuery } from "@tanstack/react-query";
import { AnimatePresence, motion } from "motion/react";
import { api, type AccountSummary, type Instance } from "../../api";
import type { FpsSource } from "../../bindings/FpsSource";
import type { GpuAdapter } from "../../bindings/GpuAdapter";
import { qk, useGpuAdapters, useGroups, useMetrics, useSystemUsage, useTunerPick, withGroupDefaults } from "../../data";
import { isRtl, t, type Key } from "../../i18n";
import { Button, IconButton } from "../../ui/Button";
import { Icon } from "../../ui/Icon";
import { Meter } from "../../ui/Meter";
import { Morph, Num, SPRING, Swap, TWEEN } from "../../ui/motion";
import { StatusPill } from "../../ui/Status";
import { toastError } from "../../ui/Toast";
import { accountName, Avatar } from "../accounts/shared";
import { gpuFact } from "../performance/presets";
import { launchOne, useLaunchStep } from "../launch/launchQueue";
import { STATES, uptime } from "../launch/Running";
import { mb, pct, whole } from "../monitor/format";
import { ClientPicture, statePill, usePicture } from "./ClientPicture";
import type { MenuAt } from "./ClientMenu";
import type { PreviewFps } from "./previewFps";
import type { useGridDrag } from "./useGridDrag";
import { CLIENT_WHY, holdCause, tunedTag, type Line } from "./home/decisionText";

export type GripProps = ReturnType<ReturnType<typeof useGridDrag>["grip"]>;
export type CardActions = {
  size: (accountId: number, width: number | null) => void;
  sizing: () => void;
  menu: (at: MenuAt) => void;
  pick: (id: string, range: boolean) => void;
  grip: (id: string) => GripProps;
};
type Tag = { label: string; tip?: string; tone?: "attention" | "busy" };

const capitalized = (s: string) => s.charAt(0).toLocaleUpperCase() + s.slice(1);

export const FPS_TIP: Record<Exclude<FpsSource, "global" | "roblox">, Key> = {
  explicit: "dashboard.launchFpsCap",
  own: "dashboard.accountFpsCap",
  profile: "dashboard.profileFpsCap",
  rule: "dashboard.ruleFpsCap",
  group: "dashboard.groupFpsCap",
  tuner: "dashboard.tunerFpsCap",
};

const nextText = (i: Instance, now: number) =>
  i.next
    .slice(0, 2)
    .map((n) => t(`dashboard.next.${n.kind}`, { time: n.at - now < 60_000 ? t("dashboard.next.soon") : uptime(now, n.at) }))
    .join(" · ");

export const clientName = (i: Instance, a: AccountSummary | undefined) => (a ? accountName(a) : t("dashboard.account", { id: i.accountId }));

export const cardFlex = (width: number | undefined, detailed: boolean) => {
  const base = detailed ? 280 : 180;
  const minWidth = `min(${detailed ? 260 : 160}px, 100%)`;
  return width ? { flex: `0 1 ${width}px`, minWidth } : { flex: `1 1 ${base}px`, maxWidth: base * 1.25, minWidth };
};

export function cardKeys(i: Instance, hidden: boolean, menu: (at: MenuAt) => void, show: () => unknown, pick?: (range: boolean) => void) {
  return {
    onKeyDown: (e: KeyboardEvent<HTMLElement>) => {
      if (e.target !== e.currentTarget) return;
      if (e.key === "Enter") void show();
      if (pick && e.key === " ") {
        e.preventDefault();
        pick(e.shiftKey);
      }
      // The webview may not turn this key into a contextmenu event.
      if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
        e.preventDefault();
        const r = e.currentTarget.getBoundingClientRect();
        menu({ inst: i, hidden, x: r.left + 12, y: r.top + 12, from: e.currentTarget });
      }
    },
    onContextMenu: (e: MouseEvent<HTMLElement>) => {
      e.preventDefault();
      menu({ inst: i, hidden, x: e.clientX, y: e.clientY, from: e.currentTarget });
    },
  };
}

export function GameName({ placeId }: { placeId: number | null }) {
  const g = useQuery({ queryKey: qk.game(placeId), queryFn: () => api.gameInfo(placeId!), enabled: placeId !== null }).data;
  return <span className="truncate">{placeId === null ? t("dashboard.noGameYet") : g?.name ?? t("dashboard.place", { id: placeId })}</span>;
}

function tunerTag(i: Instance, cause: Line | null): Tag | null {
  const tag = tunedTag(i.tuned);
  if (!tag || !i.tuned) return null;
  if (i.tuned.level > 0) return { label: t(tag.key, tag.params), tip: cause ? t("tuner.tag.heldWhy", { why: t(cause.key, cause.params) }) : t("tuner.tag.heldHint"), tone: "busy" };
  return i.tuned.exempt === "held" || i.tuned.exempt === "fullQuality" ? null : { label: t(tag.key, tag.params), tip: t("tuner.exemptHint") };
}

function tagsOf(i: Instance, a: AccountSummary | undefined, afkOn: boolean, adapters: GpuAdapter[] | undefined, cause: Line | null) {
  const on = i.appliedLimits;
  const own = on.boost ? { ...i.limits, cpuCap: null, eco: false, trimEveryMin: null } : i.limits;
  const tags: Tag[] = [];
  if (i.held) tags.push({ label: t("dashboard.held"), tip: t("dashboard.heldHint") });
  if (a?.fullQuality) tags.push({ label: t("accounts.detail.fullQuality"), tip: t("accounts.detail.fullQualityHint") });
  if (on.boost) tags.push({ label: t("dashboard.boosted"), tip: t("dashboard.boostedHint") });
  const tuner = tunerTag(i, cause);
  if (tuner) tags.push(tuner);
  if (i.throttled && on.cpuCap !== null) tags.push({ label: t("dashboard.throttled"), tip: t("dashboard.throttledHint"), tone: "attention" });
  if (own.cpuCap !== null) tags.push({ label: t("dashboard.cpuPct", { pct: on.cpuCap ?? own.cpuCap }) });
  if (own.eco) tags.push({ label: t("dashboard.efficiency") });
  if (own.trimEveryMin) tags.push({ label: capitalized(t("launch.limits.trimItem")) });
  if (own.affinity !== null) tags.push({ label: capitalized(t("launch.limits.coresItem")) });
  if (afkOn && !i.antiAfk) tags.push({ label: `${t("dashboard.antiAfk")} · ${t("common.off")}` });
  if (i.micro) tags.push({ label: t("dashboard.micro") });
  if (i.fpsInForce && i.fpsSource !== "global" && i.fpsSource !== "roblox") tags.push({ label: t("dashboard.fpsCap", { fps: i.fpsInForce }), tip: t(FPS_TIP[i.fpsSource]) });
  const gpu = gpuFact(i, adapters);
  if (gpu) tags.push({ label: gpu.label, tip: gpu.tip, tone: gpu.other ? "attention" : undefined });
  const inherited = [
    on.cpuCap !== null && own.cpuCap === null && !i.throttled && t("dashboard.cpuPct", { pct: on.cpuCap }),
    on.eco && !own.eco && t("dashboard.efficiency"),
    !!on.trimEveryMin && own.trimEveryMin === null && capitalized(t("launch.limits.trimItem")),
    on.affinity !== null && own.affinity === null && capitalized(t("launch.limits.coresItem")),
    i.fpsSource === "global" && !!i.fpsInForce && t("dashboard.fpsCap", { fps: i.fpsInForce }),
  ].filter((s): s is string => !!s);
  if (inherited.length) tags.push({ label: t("dashboard.fromSettingsCount", { count: inherited.length }), tip: `${t("dashboard.fromSettings")}: ${inherited.join(" · ")}` });
  return tags;
}

function Usage({ id }: { id: string }) {
  const m = useMetrics().data?.find((x) => x.instanceId === id);
  const ram = useSystemUsage(true).data?.memTotalMb;
  const commit = m && t("dashboard.memCommit", { memory: mb(m.memoryMb), commit: mb(m.privateMb) });
  return (
    <div className="home-usage">
      <span className="home-mini">
        <span className="home-mini-label">{t("home.cpu")}</span>
        <Meter value={m?.cpuPct ?? null} label={t("home.cpu")} className="home-mini-bar" />
        <Num value={m?.cpuPct} format={pct} />
      </span>
      <span className="home-mini" data-tip={commit}>
        <span className="home-mini-label">{t("home.memory")}</span>
        <Meter value={m && ram ? m.memoryMb : null} max={ram || 1} label={commit ?? t("home.memory")} className="home-mini-bar" />
        <Num value={m?.memoryMb} format={mb} />
      </span>
      {m?.fps != null && (
        <span className="home-mini" data-tip={t("monitor.fpsHint")}>
          <span className="home-mini-label">{t("monitor.fps")}</span>
          <Num value={m.fps} format={whole} />
        </span>
      )}
      {m && m.fps === null && m.frameWhy && m.frameWhy !== "ok" && (
        <span className="home-mini min-w-0" data-tip={t("monitor.fpsHint")}>
          <span className="home-mini-label">{t("monitor.fps")}</span>
          <span className="truncate">{t(CLIENT_WHY[m.frameWhy])}</span>
        </span>
      )}
      {m?.fpsLow != null && (
        <span className="home-mini" data-tip={t("monitor.fpsLowHint")}>
          <span className="home-mini-label">{t("monitor.fpsLow")}</span>
          <Num value={m.fpsLow} format={whole} />
        </span>
      )}
    </div>
  );
}

function SizeHandle({ name, detailed, tab, onSize, onSizing }: { name: string; detailed: boolean; tab: number; onSize: (width: number | null) => void; onSizing: () => void }) {
  const from = useRef<{ x: number; y: number; w: number; moved?: boolean } | null>(null);
  const end = (e: { currentTarget: Element }) => {
    if (from.current?.moved) {
      onSizing();
      onSize(parseFloat(tile(e).style.flexBasis));
    }
    from.current = null;
  };
  const tile = (e: { currentTarget: Element }) => e.currentTarget.closest<HTMLElement>(".tile")!;
  const fit = (el: HTMLElement, w: number) => Math.round(Math.max(detailed ? 260 : 160, Math.min(el.parentElement!.clientWidth, w)));
  return (
    <button
      type="button"
      className="size-handle"
      tabIndex={tab}
      aria-label={t("dashboard.resizeCard", { name })}
      data-tip={t("dashboard.resizeHint")}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        from.current = { x: e.clientX, y: e.clientY, w: tile(e).getBoundingClientRect().width };
      }}
      onPointerMove={(e) => {
        const f = from.current;
        if (!f || (!f.moved && Math.hypot(e.clientX - f.x, e.clientY - f.y) < 4)) return;
        f.moved = true;
        onSizing();
        const el = tile(e);
        const [dx, dy] = [(e.clientX - f.x) * (isRtl() ? -1 : 1), ((e.clientY - f.y) * 16) / 9];
        const w = fit(el, f.w + (Math.abs(dx) > Math.abs(dy) ? dx : dy));
        el.style.flex = `0 1 ${w}px`;
        el.style.maxWidth = "none";
      }}
      onPointerUp={end}
      onPointerCancel={end}
      onDoubleClick={() => onSize(null)}
      onKeyDown={(e) => {
        const out = isRtl() ? -20 : 20;
        const step = ({ ArrowLeft: -out, ArrowDown: -20, ArrowRight: out, ArrowUp: 20 } as Record<string, number>)[e.key];
        if (e.key === "Home") onSize(null);
        else if (step) onSize(fit(tile(e), tile(e).getBoundingClientRect().width + step));
        else return;
        e.preventDefault();
      }}
    >
      <svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round">
        <path d="M9 2 2 9M9 6 6 9" />
      </svg>
    </button>
  );
}

export const ClientCard = memo(function ClientCard({ inst: i, account: a, detailed, width, menuOpen, actions, closing, afkOn, fps, now, selected }: {
  inst: Instance;
  account: AccountSummary | undefined;
  detailed: boolean;
  width: number | undefined;
  menuOpen: boolean;
  actions: CardActions;
  closing: boolean;
  afkOn: boolean;
  fps: PreviewFps;
  now: number;
  selected: boolean;
}) {
  const onMenu = actions.menu;
  const onPick = (range: boolean) => actions.pick(i.id, range);
  const covered = useRef(false);
  const pic = usePicture(i.id, fps, covered);
  const status = pic.status;
  const [inside, setInside] = useState(false);
  const step = useLaunchStep();
  const tab = inside ? 0 : -1;
  const noWindow = status === "noWindow" || (status === null && i.state === "starting");
  const hidden = status === "minimized";
  const name = clientName(i, a);
  const rejoining = i.relaunching && i.state === "disconnected";
  const again = i.state === "disconnected" && !i.relaunching && a ? a : null;
  const advice = i.state === "disconnected" && !i.note ? i.advice : null;
  const pill = statePill(i, closing, pic);
  covered.current = !!pill || menuOpen;
  const groups = useGroups().data;
  const adapters = useGpuAdapters().data;
  const heldBack = !!i.tuned?.level;
  const cause = useTunerPick((s) => (heldBack ? holdCause(s.decisions, i.id) : null)).data ?? null;
  const tags = detailed ? tagsOf(i, a && withGroupDefaults(a, groups ?? []), afkOn, adapters, cause) : [];
  const show = () => api.instanceShow(i.id, "focus").catch(toastError);
  const minimize = () => api.instanceShow(i.id, hidden ? "restore" : "minimize").catch(toastError);
  const menuFrom = (e: MouseEvent<HTMLElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    onMenu({ inst: i, hidden, x: r.right, y: r.top - 8, from: e.currentTarget, beside: r.left });
  };
  const next = nextText(i, now);
  const more = <IconButton icon="dots" label={t("home.moreFor", { name })} aria-haspopup="menu" aria-expanded={menuOpen} tabIndex={tab} onClick={menuFrom} />;

  return (
    <div
      role="group"
      tabIndex={0}
      aria-label={`${t("dashboard.cardLabel", { name, state: pill?.label ?? STATES[i.state][0] })}${selected ? ` ${t("home.sel.selected")}` : ""}`}
      data-group={i.accountId}
      data-id={i.id}
      data-flip
      data-selected={selected || undefined}
      className={`tile panel home-card ${detailed ? "" : "home-card-compact"}`}
      style={cardFlex(width, detailed)}
      data-tip={detailed ? undefined : next || undefined}
      onFocus={() => setInside(true)}
      onBlur={(e) => !e.currentTarget.contains(e.relatedTarget) && setInside(false)}
      onMouseDown={(e) => e.shiftKey && e.preventDefault()}
      onClickCapture={(e) => {
        if (!(e.ctrlKey || e.metaKey || e.shiftKey)) return;
        e.preventDefault();
        e.stopPropagation();
        onPick(e.shiftKey);
      }}
      onDoubleClick={(e) => {
        if (!(e.ctrlKey || e.metaKey || e.shiftKey || (e.target as Element).closest("button, .home-pic"))) void show();
      }}
      {...cardKeys(i, hidden, onMenu, show, onPick)}
    >
      <ClientPicture pic={pic} onShow={() => void show()}>
        <AnimatePresence initial={false}>
          {pill && (
            <motion.div
              key="pill"
              className="home-pill"
              data-tip={pill.tip}
              initial={{ opacity: 0, scale: 0.92 }}
              animate={{ opacity: 1, scale: 1, transition: SPRING.snappy }}
              exit={{ opacity: 0, scale: 0.92, transition: TWEEN.exit }}
            >
              <Morph>
                <StatusPill tone={pill.tone} pulse={pill.pulse} label={<Swap k={pill.label}>{pill.label}</Swap>} />
              </Morph>
            </motion.div>
          )}
        </AnimatePresence>
        <button type="button" className="grip" tabIndex={tab} aria-label={t("accounts.reorder", { name })} {...actions.grip(i.id)}>
          <Icon name="grip" size={14} />
        </button>
        {!detailed && (
          <div className="home-act">
            <IconButton icon="eye" label={t("home.show")} disabled={noWindow} tabIndex={tab} onClick={show} />
            {again ? (
              <IconButton icon="play" label={step ?? t("home.playAgain")} disabled={step !== null} tabIndex={tab} onClick={() => void launchOne(again, i.target, i.fpsCap)} />
            ) : (
              <IconButton icon={hidden ? "external" : "minimize"} label={hidden ? t("dashboard.restore") : t("dashboard.minimize")} disabled={noWindow} tabIndex={tab} onClick={minimize} />
            )}
            {more}
          </div>
        )}
      </ClientPicture>
      {detailed ? (
        <div className="home-info">
          <div className="flex items-center gap-2.5 min-w-0">
            {a && <Avatar account={a} size={32} />}
            <div className="flex-1 min-w-0 flex flex-col">
              <span className="font-medium truncate">{name}</span>
              <span className="flex gap-1 text-[13px] text-fg-2 min-w-0">
                <GameName placeId={i.placeId} />
                <span className="flex-none tabular-nums">· {uptime(i.startedAt, now)}</span>
              </span>
            </div>
          </div>
          {next && <p className="text-[13px] text-fg-2 truncate">{next}</p>}
          {i.note && !rejoining && <p className="alert text-[13px]">{i.note}</p>}
          {advice && <p className="text-[13px] text-fg-2">{advice.what}</p>}
          {tags.length > 0 && (
            <div className="flex flex-wrap gap-1">
              {tags.map((g) => (
                <span key={g.label} className={`tag ${g.tone === "attention" ? "text-attention" : ""}`} data-tone={g.tone === "busy" ? g.tone : undefined} data-tip={g.tip} tabIndex={g.tip ? tab : undefined}>
                  {g.label}
                  {g.tip && <span className="sr-only"> {g.tip}</span>}
                </span>
              ))}
            </div>
          )}
          <Usage id={i.id} />
          <div className="flex gap-1.5 pe-3.5">
            <Button size="md" icon="eye" className="flex-1 min-w-0" disabled={noWindow} tabIndex={tab} onClick={show}>
              {t("home.show")}
            </Button>
            {again ? (
              <Button size="md" icon="play" className="flex-1 min-w-0" disabled={step !== null} tabIndex={tab} onClick={() => void launchOne(again, i.target, i.fpsCap)}>
                <span className="truncate">{step ?? t("home.playAgain")}</span>
              </Button>
            ) : (
              <Button size="md" icon={hidden ? "external" : "minimize"} className="flex-1 min-w-0" disabled={noWindow} tabIndex={tab} onClick={minimize}>
                {hidden ? t("dashboard.restore") : t("dashboard.minimize")}
              </Button>
            )}
            {more}
          </div>
        </div>
      ) : (
        <div className="flex flex-col gap-0.5 min-w-0 ps-1 pe-5 pb-0.5">
          <span className="font-medium truncate text-[13px]">{a?.username ?? name}</span>
          {i.note && !rejoining && <span className="alert text-[12px]">{i.note}</span>}
          {advice && <span className="text-[12px] text-fg-2 truncate">{advice.what}</span>}
          {next && <span className="sr-only">{next}</span>}
        </div>
      )}
      <SizeHandle name={name} detailed={detailed} tab={tab} onSize={(w) => actions.size(i.accountId, w)} onSizing={actions.sizing} />
    </div>
  );
});

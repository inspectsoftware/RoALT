import { useEffect, useRef, useState } from "react";
import { api, type AccountSummary } from "../../../api";
import { requestNavigation } from "../../../app/navigation";
import type { FrameWhy } from "../../../bindings/FrameWhy";
import type { Load } from "../../../bindings/Load";
import type { MainTuning } from "../../../bindings/MainTuning";
import type { RampPlan } from "../../../bindings/RampPlan";
import type { Room } from "../../../bindings/Room";
import type { TunerMode } from "../../../bindings/TunerMode";
import type { TunerPhase } from "../../../bindings/TunerPhase";
import type { TunerStatus } from "../../../bindings/TunerStatus";
import { useInstances, useSetSettings, useSettings, useSystemUsage, useTuner, useTunerPick, useUpdateAccount } from "../../../data";
import { fmtList, fmtNum, t, type Key } from "../../../i18n";
import { announce } from "../../../ui/a11y";
import { Disclosure } from "../../../ui/Bits";
import { Button, IconButton } from "../../../ui/Button";
import { Segmented } from "../../../ui/controls";
import { Icon } from "../../../ui/Icon";
import { Meter } from "../../../ui/Meter";
import { Num } from "../../../ui/motion";
import { MenuItem, Popover, useAnchor } from "../../../ui/Popover";
import { StatusPill, type Tone } from "../../../ui/Status";
import { json, useStored } from "../../../ui/stored";
import { toastError } from "../../../ui/Toast";
import { accountName, ago } from "../../accounts/shared";
import { useNow } from "../../launch/Running";
import { pct } from "../../monitor/format";
import { FRAME_WHY } from "../../performance/frameTiming";
import { FrameTimingFix } from "../../performance/FrameTimingFix";
import { GPU_LABEL } from "../../performance/presets";
import { jumpTo } from "../../settings/jumpTo";
import { Mini } from "../HomeToolbar";
import { announceWait, decisionRows, ecoOnly, nowLine, ROOM_LIMIT, type DecisionRow, type Line } from "./decisionText";
import { TunerLogDialog } from "./TunerLogDialog";
import { PickList, SuggestionCard } from "./TunerPicks";
import { TuneSheet } from "./TuneSheet";
import type { CockpitShape } from "./useCockpitShape";

const PHASE: Record<TunerPhase, [Key, Tone]> = {
  off: ["tuner.phase.off", "neutral"],
  noMain: ["tuner.phase.noMain", "neutral"],
  mainNotRunning: ["tuner.phase.mainNotRunning", "neutral"],
  mainHeld: ["tuner.phase.mainHeld", "neutral"],
  mainLoading: ["tuner.phase.mainLoading", "info"],
  noAlts: ["tuner.phase.noAlts", "neutral"],
  learning: ["tuner.phase.learning", "info"],
  steady: ["tuner.phase.steady", "ok"],
  protecting: ["tuner.phase.protecting", "attention"],
  easing: ["tuner.phase.easing", "info"],
  notAlts: ["tuner.phase.notAlts", "warn"],
  checking: ["tuner.phase.checking", "info"],
  ramping: ["tuner.phase.ramping", "info"],
};

const MODES: { value: TunerMode; label: Key }[] = [
  { value: "off", label: "common.off" },
  { value: "watch", label: "settings.tunerWatch" },
  { value: "auto", label: "settings.tunerAuto" },
];

const SHOWN = { strip: 5, rail: 3 } as const;
const ECO_PHASES: ReadonlySet<TunerPhase> = new Set(["steady", "protecting", "easing", "notAlts"]);
const say = (l: Line) => t(l.key, l.params);
const ms = (n: number) => Math.round(n);

function Readout({ main }: { main: MainTuning }) {
  const tail = main.tailMs === null ? null : main.usualTailMs === null
    ? t("tuner.tail", { ms: ms(main.tailMs) })
    : t("tuner.tailUsual", { ms: ms(main.tailMs), usual: ms(main.usualTailMs) });
  return (
    <span className="tuner-readout">
      {main.fps !== null && (
        <span className="tuner-fps">
          {fmtNum(Math.round(main.fps))}
          <span className="tuner-unit">{t("monitor.fps")}</span>
        </span>
      )}
      {tail && <span className={main.verdict === "bad" ? "text-attention" : undefined} data-tip={t("tuner.tailHint")}>{tail}</span>}
    </span>
  );
}

function Row({ row, now }: { row: DecisionRow; now: number }) {
  const detail = row.details.map(say).join(" · ");
  return (
    <span className="tuner-row" data-would={row.would || undefined}>
      <span className="tuner-row-text" data-tip={detail || undefined}>{say(row.text)}</span>
      {detail && <span className="tuner-row-detail">{detail}</span>}
      <time className="tuner-row-time" dateTime={new Date(row.atMs).toISOString()}>{ago(row.atMs, now)}</time>
    </span>
  );
}

function usePoliteAnnounce(text: string | null) {
  const said = useRef<{ text: string | null; at: number | null }>({ text, at: null });
  useEffect(() => {
    if (text === null || text === said.current.text) return;
    if (said.current.text === null) {
      said.current.text = text;
      return;
    }
    const id = setTimeout(() => {
      said.current = { text, at: Date.now() };
      announce(text);
    }, announceWait(said.current.at, Date.now()));
    return () => clearTimeout(id);
  }, [text]);
}

function LoadRows({ load }: { load: Load }) {
  const rows = [
    { key: "cpu", label: t("home.cpu"), tip: undefined, value: load.cpuPct },
    { key: "ram", label: t("home.memory"), tip: undefined, value: load.ramPct },
    ...load.gpus.map((g, n) => ({ key: `gpu${n}`, label: g.name, tip: g.kind ? t(GPU_LABEL[g.kind]) : undefined, value: g.pct })),
  ];
  return (
    <dl className="tuner-load" aria-label={t("tuner.load")}>
      {rows.map((r) => (
        <div key={r.key} className="tuner-load-row">
          <dt className="truncate" data-tip={r.tip ? `${r.label} · ${r.tip}` : r.label}>{r.label}</dt>
          <dd>
            <Meter value={r.value} label={r.label} className="tuner-load-bar" />
            <Num value={r.value} format={pct} className="tuner-load-num tabular-nums" />
          </dd>
        </div>
      ))}
    </dl>
  );
}

function RoomLine({ room }: { room: Room }) {
  const limit = t(ROOM_LIMIT[room.limit]);
  return (
    <span className="tuner-room">
      {room.more > 0 ? t("tuner.room", { n: fmtNum(room.more), limit }) : t("tuner.roomNone", { limit })}
      <span className="tag">{t(room.confidence === "measured" ? "tuner.measured" : "tuner.estimate")}</span>
    </span>
  );
}

function TuneNow({ status }: { status: TunerStatus }) {
  const [asking, setAsking] = useState(false);
  const [sheet, setSheet] = useState(false);
  const run = status.run;
  const check = () => {
    setSheet(false);
    setAsking(true);
    void api.tunerCheck().catch(toastError).finally(() => setAsking(false));
  };
  const ramp = (plan: RampPlan) => {
    setSheet(false);
    setAsking(true);
    void api.tunerRampStart(plan).catch(toastError).finally(() => setAsking(false));
  };
  return (
    <>
      {run ? (
        <span className="tuner-tune">
          <span className="tabular-nums">
            {run.kind === "ramp"
              ? t("tuner.run.ramp", { step: run.step, of: run.of, minutes: Math.max(1, Math.round(run.etaS / 60)) })
              : t("tuner.run.progress", { step: run.step, of: run.of, seconds: run.etaS })}
          </span>
          <Button variant="ghost" size="sm" onClick={() => void api.tunerStop().catch(toastError)}>
            {t("tuner.stop")}
          </Button>
        </span>
      ) : (
        <Button variant="ghost" size="sm" busy={asking} disabled={asking} aria-haspopup="dialog" onClick={() => setSheet(true)}>
          {t("tuner.tuneNow")}
        </Button>
      )}
      <TuneSheet open={sheet} status={status} onClose={() => setSheet(false)} onCheck={check} onRamp={ramp} />
    </>
  );
}

function why(status: TunerStatus): Exclude<FrameWhy, "ok"> | null {
  const w = status.main && status.main.frameWhy !== "ok" ? status.main.frameWhy : status.cpuOnly;
  return w && w !== "ok" ? w : null;
}

export function TunerPanel({ byId, shape }: { byId: ReadonlyMap<number, AccountSummary>; shape: Exclude<CockpitShape, "compact"> }) {
  const status = useTuner().data;
  const settings = useSettings().data;
  const setSettings = useSetSettings();
  const now = useNow(15_000);
  const [log, setLog] = useState(false);
  const name = (accountId: number | null) => {
    const a = accountId === null ? undefined : byId.get(accountId);
    return a ? accountName(a) : accountId === null ? t("tuner.anAlt") : t("dashboard.account", { id: accountId });
  };
  const instances = useInstances().data;
  const perAlt = (status?.alts ?? [])
    .filter((a) => a.cost !== null)
    .map((a) => `${name(instances?.find((i) => i.id === a.instanceId)?.accountId ?? null)} · ${pct(a.cost)}`);
  const lastCheck = status?.decisions.find((d) => d.kind === "checked" || d.kind === "rampDone")?.id;
  const rows = (status ? decisionRows(status.decisions, name, fmtList).slice(0, SHOWN[shape]) : []).map((r) =>
    r.id === lastCheck && perAlt.length > 0 ? { ...r, details: [...r.details, { key: "tuner.check.perAlt" as const, params: { list: fmtList(perAlt) } }] } : r,
  );
  const phase = status ? t(PHASE[status.phase][0]) : "";
  const live = status && status.phase !== "off" && status.phase !== "noMain";
  usePoliteAnnounce(!live ? null : rows[0] ? `${phase}. ${say(rows[0].text)}` : phase);
  if (!status || !settings || status.phase === "off" || status.phase === "noMain") return null;
  const tone = PHASE[status.phase][1];
  const main = status.main;
  const fix = why(status);
  const pill = <StatusPill tone={tone} label={phase} detail={status.mode === "watch" ? t("tuner.watchOnly") : undefined} pulse={status.phase === "learning" || status.phase === "protecting"} />;
  const mode = (
    <Segmented
      label={t("tuner.modeLabel")}
      value={settings.tuner.mode}
      options={MODES.map((m) => ({ value: m.value, label: t(m.label) }))}
      onChange={(mode) => setSettings.mutate({ tuner: { ...settings.tuner, mode } })}
    />
  );
  const gear = <IconButton icon="settings" label={t("app.nav.settings")} onClick={() => jumpTo("tuner")} />;
  const logButton = (
    <Button variant="ghost" size="sm" aria-haspopup="dialog" onClick={() => setLog(true)}>
      {t("tuner.log")}
    </Button>
  );
  const dialog = <TunerLogDialog open={log} onClose={() => setLog(false)} name={name} />;

  if (shape === "rail") {
    const line = nowLine(status);
    const eco = ECO_PHASES.has(status.phase) && ecoOnly(status.alts);
    return (
      <section className="panel tuner-rail" aria-label={t("settings.tuner")}>
        <div className="tuner-rail-head">
          <span className="tuner-strip-title">
            <Icon name="gauge" size={15} />
            {t("settings.tuner")}
          </span>
          {gear}
        </div>
        {pill}
        {mode}
        {line && <p className="tuner-now">{say(line)}</p>}
        {eco && <p className="tuner-now">{t("tuner.now.ecoOnly")}</p>}
        <TuneNow status={status} />
        {fix && <FrameTimingFix why={fix} timing={status.frameTiming} />}
        <LoadRows load={status.load} />
        {status.room && <RoomLine room={status.room} />}
        {status.suggestion && <SuggestionCard suggestion={status.suggestion} />}
        {status.picks.length > 0 && (
          <div className="tuner-rail-picks">
            <h3 className="section-title">{t("tuner.pick.title")}</h3>
            <PickList picks={status.picks} />
          </div>
        )}
        <div className="tuner-rail-log">
          <div className="tuner-rail-log-head">
            <h3 className="section-title">{t("tuner.recent")}</h3>
            {logButton}
          </div>
          {rows.length === 0 ? (
            <p className="text-fg-3">{t("tuner.none")}</p>
          ) : (
            <ol className="tuner-list">
              {rows.map((r) => (
                <li key={r.id}>
                  <Row row={r} now={now} />
                </li>
              ))}
            </ol>
          )}
        </div>
        {dialog}
      </section>
    );
  }

  const [latest, ...older] = rows;
  return (
    <section className="notice tuner-strip" data-shape={shape} aria-label={t("settings.tuner")}>
      <span className="tuner-strip-title">
        <Icon name="gauge" size={15} />
        {t("settings.tuner")}
      </span>
      {pill}
      {main && <Readout main={main} />}
      {status.room && <RoomLine room={status.room} />}
      {fix && (
        <span className="tuner-why">
          {t(FRAME_WHY[fix])}
          {status.cpuOnly !== null && ` · ${t("tuner.cpuOnly")}`}
        </span>
      )}
      <span className="tuner-strip-end">
        <TuneNow status={status} />
        {mode}
        {logButton}
        {gear}
      </span>
      {status.suggestion && <SuggestionCard suggestion={status.suggestion} />}
      <div className="tuner-strip-log">
        {!latest ? (
          <p className="text-fg-3">{t("tuner.none")}</p>
        ) : older.length === 0 ? (
          <Row row={latest} now={now} />
        ) : (
          <Disclosure summary={<Row row={latest} now={now} />}>
            <ol className="tuner-list" aria-label={t("tuner.recent")}>
              {older.map((r) => (
                <li key={r.id}>
                  <Row row={r} now={now} />
                </li>
              ))}
            </ol>
          </Disclosure>
        )}
      </div>
      {dialog}
    </section>
  );
}

type Prompt = "noMain" | "off";
const PROMPTS = "roalt.tunerPrompt";
const PROMPT_TEXT: Record<Prompt, Key> = { noMain: "tuner.prompt.noMain", off: "tuner.prompt.off" };
const MAIN_MENU = "tuner-main-menu";

const useDismissed = () =>
  useStored(PROMPTS, (s) => {
    const v = json(s);
    return Array.isArray(v) ? v.filter((x): x is Prompt => x === "noMain" || x === "off") : [];
  }, JSON.stringify);

export function TunerCompact({ marked, running }: { marked: boolean; running: AccountSummary[] }) {
  const settings = useSettings().data;
  const setSettings = useSetSettings();
  const update = useUpdateAccount();
  const menu = useAnchor();
  const system = useSystemUsage(true).data;
  const room = useTunerPick((s) => s.room).data;
  const [dismissed, setDismissed] = useDismissed();
  const prompt: Prompt | null = !marked ? "noMain" : settings?.tuner.mode === "off" ? "off" : null;
  const shown = prompt && !dismissed.includes(prompt) ? prompt : null;
  return (
    <section className="notice tuner-compact" aria-label={t("tuner.load")}>
      <Mini label={t("home.cpu")} value={system?.cpuPct ?? null} />
      <Mini label={t("home.memory")} value={system ? (system.memUsedMb / Math.max(1, system.memTotalMb)) * 100 : null} />
      {room && <RoomLine room={room} />}
      {shown && (
        <span className="tuner-compact-prompt">
          <Icon name="gauge" size={15} />
          <span className="min-w-0">{t(PROMPT_TEXT[shown])}</span>
          {shown === "off" && settings ? (
            <Button variant="ghost" size="sm" onClick={() => setSettings.mutate({ tuner: { ...settings.tuner, mode: "watch" } })}>
              {t("launch.multi.turnOn")}
            </Button>
          ) : shown === "noMain" && running.length > 0 ? (
            <>
              <Button variant="ghost" size="sm" iconEnd="chevron" popoverTarget={MAIN_MENU} style={menu.style}>
                {t("home.makeMain")}
              </Button>
              <Popover id={MAIN_MENU} anchor={menu.name} placement="below-end" role="menu" label={t("home.makeMain")}>
                {running.map((a) => (
                  <MenuItem key={a.id} icon="star" onSelect={() => update.mutate({ id: a.id, patch: { main: true } })}>
                    {accountName(a)}
                  </MenuItem>
                ))}
              </Popover>
            </>
          ) : (
            <Button variant="ghost" size="sm" onClick={() => requestNavigation("accounts")}>
              {t("app.nav.accounts")}
            </Button>
          )}
          <IconButton
            icon="x"
            size="sm"
            label={t("common.dismiss")}
            onClick={() => setDismissed([...dismissed, shown])}
          />
        </span>
      )}
    </section>
  );
}

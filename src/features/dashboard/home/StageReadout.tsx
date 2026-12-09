import type { FrameTiming } from "../../../api";
import type { FrameWhy } from "../../../bindings/FrameWhy";
import type { MainTuning } from "../../../bindings/MainTuning";
import type { Verdict } from "../../../bindings/Verdict";
import { fmtNum, t, type Key } from "../../../i18n";
import { StatusPill, type Tone } from "../../../ui/Status";
import { NONE, whole } from "../../monitor/format";
import { FrameTimingFix } from "../../performance/FrameTimingFix";
import { FPS_TIP } from "../ClientCard";

const VERDICT: Record<Verdict, [Tone, Key]> = {
  smooth: ["ok", "tuner.verdict.smooth"],
  okay: ["neutral", "tuner.verdict.okay"],
  bad: ["attention", "tuner.verdict.bad"],
};

function Fact({ label, tip, children }: { label: string; tip?: string; children: string }) {
  return (
    <div className="stage-fact" data-tip={tip}>
      <dt>{label}</dt>
      <dd className="tabular-nums">{children}</dd>
    </div>
  );
}

const num = (n: number | null | undefined) => (n == null ? NONE : whole(n));
const ms = (n: number | null | undefined) => (n == null ? NONE : t("servers.pingMs", { ms: Math.round(n) }));

export function StageReadout({ main, why, held, timing }: { main: MainTuning | null; why: FrameWhy | null; held: boolean; timing: FrameTiming }) {
  const last = main?.history.at(-1);
  const frameMs = last && last.frames >= 2 ? last.avgMs : null;
  const source = main?.capSource;
  const capTip = !source || source === "roblox" ? undefined : source === "global" ? t("dashboard.fromSettings") : t(FPS_TIP[source]);
  const tail = main?.tailMs != null && main.usualTailMs != null ? t("tuner.tailUsual", { ms: Math.round(main.tailMs), usual: Math.round(main.usualTailMs) }) : t("tuner.tailHint");
  const verdict = main?.verdict ? VERDICT[main.verdict] : null;
  return (
    <div className="stage-readout">
      <div className="stage-fps">
        <span className="stage-fps-num tabular-nums">{num(main?.fps)}</span>
        <span className="stage-fps-unit">{t("monitor.fps")}</span>
        {verdict && <StatusPill tone={verdict[0]} label={t(verdict[1])} />}
      </div>
      <dl className="stage-facts">
        <Fact label={t("monitor.fpsLow")} tip={t("monitor.fpsLowHint")}>{num(main?.low)}</Fact>
        <Fact label={t("tuner.stage.frameTime")}>{ms(frameMs)}</Fact>
        <Fact label={t("tuner.stage.slowest")} tip={tail}>{ms(main?.tailMs)}</Fact>
        <Fact label={t("tuner.stage.cap")} tip={capTip}>{main ? (main.cap ? fmtNum(main.cap) : t("tuner.stage.capRoblox")) : NONE}</Fact>
      </dl>
      {held ? (
        <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] text-fg-2">{t("tuner.phase.mainHeld")}</p>
      ) : why && why !== "ok" ? (
        <FrameTimingFix why={why} timing={timing} />
      ) : main && main.fps === null ? (
        <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] text-fg-2">{t("tuner.stage.warming")}</p>
      ) : null}
    </div>
  );
}

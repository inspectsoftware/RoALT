import type { ActivityKind, Crash, CrashKind } from "../../api";
import { t, type Key } from "../../i18n";

export const CRASH_KINDS: Record<CrashKind, Key> = {
  crash: "launch.crash.crash",
  disconnect: "launch.crash.disconnect",
  hang: "launch.crash.hang",
  mem: "launch.crash.mem",
  timed: "launch.crash.timed",
};

export const ACTIVITY_KINDS: Record<ActivityKind, Key> = {
  launch: "activity.kind.launch",
  drop: "launch.crash.disconnect",
  crash: "launch.crash.crash",
  hang: "launch.crash.hang",
  signIn: "activity.kind.signIn",
  restart: "activity.kind.restart",
  gaveUp: "activity.kind.gaveUp",
  breaker: "activity.kind.breaker",
  throttled: "discord.evThrottle",
  refused: "activity.kind.refused",
  batchDone: "discord.evBatchDone",
  afkBlocked: "activity.kind.afkBlocked",
  afkMissed: "activity.kind.afkMissed",
  held: "dashboard.takeControl",
  closed: "activity.kind.closed",
  outage: "activity.kind.outage",
  recovered: "activity.kind.recovered",
  woke: "activity.kind.woke",
  fleetUpdated: "activity.kind.fleetUpdated",
  tuned: "activity.kind.tuned",
  agent: "activity.kind.agent",
  unlocked: "activity.kind.unlocked",
};

const VERDICTS: Record<string, Key> = {
  crashed: "crashes.verdict.crashed",
  noLog: "crashes.verdict.noLog",
  early: "crashes.verdict.early",
  unknown: "crashes.verdict.unknown",
};
export const verdictOf = (c: Crash) => (c.kind === "crash" && c.verdict && VERDICTS[c.verdict] ? t(VERDICTS[c.verdict]) : null);
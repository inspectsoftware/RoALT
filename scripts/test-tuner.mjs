import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { ANNOUNCE_GAP_MS, announceWait, byDay, checkBlock, CLIENT_WHY, decisionDetails, decisionRows, decisionText, ecoOnly, EXEMPT, holdCause, MERGE_MS, nowLine, pickLines, rampBlock, rampKnobs, ROOM_LIMIT, suggestionWhy, tunedActivity, tunedTag } from "../src/features/dashboard/home/decisionText.ts";
import { frameGraph, GRAPH_S, SIXTY_MS, stutterMs } from "../src/features/dashboard/home/graphMath.ts";
import { cockpitShape, RAIL_MIN_PX } from "../src/features/dashboard/home/useCockpitShape.ts";

const en = JSON.parse(readFileSync(new URL("../src/i18n/locales/en.json", import.meta.url), "utf8"));
const has = (key) => key in en || `${key}_other` in en;

const base = { id: 1, atMs: 100_000, kind: "learned", would: false, instanceId: null, accountId: null, from: 0, to: 0, cap: null, n: 0, cause: null, effect: null, context: null, relearn: null, check: null, ramp: null, pick: null };
const d = (over) => ({ ...base, ...over });
const name = (id) => (id === null ? "an alt" : `acct${id}`);

assert.deepEqual(decisionText(d({ kind: "squeeze", n: 4, to: 2 }), name), { key: "tuner.decision.squeeze", params: { count: 4 } });
assert.deepEqual(decisionText(d({ kind: "squeeze", n: 1, instanceId: "a", accountId: 7, to: 2 }), name), { key: "tuner.decision.squeezeOne", params: { name: "acct7" } });
assert.deepEqual(decisionText(d({ kind: "squeeze", n: 3, would: true }), name), { key: "tuner.would.squeeze", params: { count: 3 } });
assert.equal(decisionText(d({ kind: "ease", n: 1, instanceId: "a", accountId: 2, from: 2, to: 0 }), name).key, "tuner.decision.easeFree");
assert.equal(decisionText(d({ kind: "ease", n: 1, instanceId: "a", accountId: 2, from: 3, to: 2 }), name).key, "tuner.decision.ease");
assert.equal(decisionText(d({ kind: "released", would: true }), name).key, "tuner.would.released");
assert.deepEqual(decisionText(d({ kind: "oldCaps", n: 2 }), name), { key: "tuner.decision.oldCaps", params: { count: 2 } });
assert.equal(decisionText(d({ kind: "capRefused", n: 1, instanceId: "a", accountId: null }), name).params.name, "an alt");

const kinds = ["learned", "relearned", "squeeze", "tighten", "ease", "relapse", "released", "notAlts", "flapping", "capRefused", "cpuOnly", "framesBack", "paused", "rateLimited", "oldCaps", "checked", "rampStep", "rampDone", "suggested", "applied"];
for (const kind of kinds) {
  for (const would of [false, true]) {
    for (const shape of [{ n: 1, instanceId: "a", accountId: 1, to: 0 }, { n: 5, to: 2 }]) {
      const { key } = decisionText(d({ kind, would, ...shape }), name);
      assert.ok(has(key), `en.json lacks ${key}`);
    }
  }
}

assert.deepEqual(
  decisionDetails(d({ kind: "squeeze", cause: { signal: "tail", value: 41.4, usual: 20.6, threshold: 31 }, effect: { afterS: 12, tailBefore: 41.4, tailAfter: 23.5 }, context: "altLoading" }), name),
  [
    { key: "tuner.cause.tail", params: { value: 41, usual: 21 } },
    { key: "tuner.effect", params: { before: 41, after: 24, seconds: 12 } },
    { key: "tuner.context.altLoading", params: {} },
  ],
);
assert.deepEqual(decisionDetails(d({ kind: "relearned", relearn: "power" }), name), [{ key: "tuner.relearn.power", params: {} }]);

const check = (verdict, over = {}) => d({ kind: "checked", n: 3, check: { verdict, costPct: null, spreadPct: null, unfrozen: [], ...over } });
assert.deepEqual(decisionText(check("costs", { costPct: 24.6 }), name), { key: "tuner.check.costs", params: { cost: 25 } });
for (const verdict of ["costs", "noCost", "noisy", "tooBusy", "fewFreezable", "mainBusy", "fleet", "autoLaunch", "stalled", "stopped"]) {
  const { key } = decisionText(check(verdict), name);
  assert.equal(key, `tuner.check.${verdict}`);
  assert.ok(has(key), `en.json lacks ${key}`);
}
assert.deepEqual(
  decisionDetails({ ...check("costs", { costPct: 20, spreadPct: 3.6, unfrozen: [4, 9] }), effect: { afterS: 50, tailBefore: 24.4, tailAfter: 19.5 }, context: "battery" }, name, (names) => names.join(" + ")),
  [
    { key: "tuner.check.tails", params: { before: 24, after: 20 } },
    { key: "tuner.check.spread", params: { spread: 4 } },
    { key: "tuner.check.unfrozen", params: { names: "acct4 + acct9" } },
    { key: "tuner.context.battery", params: {} },
  ],
  "a check names its tails, the A spread, the alts it couldn't hold back and its context",
);
assert.deepEqual(decisionDetails(check("stopped"), name), [], "a stopped check has nothing more to say");
assert.equal(decisionRows([check("noCost", { unfrozen: [2] })], name)[0].details[0].params.names, "acct2", "rows join names with commas by default");
for (const key of ["tuner.check.tails", "tuner.check.spread", "tuner.check.unfrozen", "tuner.relearn.hardware", "tuner.phase.checking", "tuner.room", "tuner.measured", "tuner.estimate", "tuner.tuneNow", "tuner.stop", "tuner.run.progress"]) assert.ok(has(key), `en.json lacks ${key}`);
for (const key of Object.values(ROOM_LIMIT)) assert.ok(has(key), `en.json lacks ${key}`);
for (const signal of ["avg", "tail", "hitches", "rate", "cpu"]) assert.ok(has(`tuner.cause.${signal}`));
for (const context of ["battery", "mainGpuFull", "altLoading", "game"]) assert.ok(has(`tuner.context.${context}`));
for (const why of ["power", "cap", "version", "notAlts", "shift", "asked", "hardware"]) assert.ok(has(`tuner.relearn.${why}`));
assert.ok(has("tuner.effect"));

const ramped = (ramp, over = {}) => d({ kind: "rampDone", n: 3, ramp, ...over });
for (const end of ["smooth", "ram", "cpu", "gpu", "allFit", "refused", "noJoin", "stopped", "fleet", "autoLaunch", "mainBusy", "stalled"]) {
  const { key, params } = decisionText(ramped(end), name);
  assert.equal(key, `tuner.ramp.${end}`);
  assert.ok(has(key), `en.json lacks ${key}`);
  assert.equal(params.n, 3);
}
assert.equal(decisionText(ramped(null), name).key, "tuner.ramp.stopped", "an old rampDone row without an end still reads");
assert.deepEqual(decisionText(d({ kind: "rampStep", n: 1, instanceId: "a", accountId: 5 }), name), { key: "tuner.decision.rampStep", params: { name: "acct5" } });
assert.deepEqual(
  decisionDetails(d({ kind: "rampStep", n: 1, instanceId: "a", accountId: 5, pick: { fpsCap: 20, gpu: "powerSaving" } }), name),
  [{ key: "tuner.ramp.cap", params: { cap: 20 } }, { key: "tuner.ramp.lanePowerSaving", params: {} }],
  "a ramp step names the launch knobs it tried",
);
assert.deepEqual(decisionDetails(d({ kind: "rampStep", n: 1, pick: { fpsCap: null, gpu: "highPerformance" } }), name), [{ key: "tuner.ramp.laneHighPerformance", params: {} }]);
for (const key of ["tuner.ramp.cap", "tuner.ramp.lanePowerSaving", "tuner.ramp.laneHighPerformance", "tuner.phase.ramping", "tuner.run.ramp"]) assert.ok(has(key), `en.json lacks ${key}`);

const t0 = 1_000_000;
const newestFirst = [
  d({ id: 6, atMs: t0 + 40_000, kind: "ease", n: 1, instanceId: "a", accountId: 1, from: 2, to: 0 }),
  d({ id: 5, atMs: t0 + 9_000, kind: "relapse", n: 1, instanceId: "b", accountId: 2, from: 0, to: 2 }),
  d({ id: 4, atMs: t0 + 4_000, kind: "squeeze", n: 2, to: 2 }),
  d({ id: 3, atMs: t0, kind: "squeeze", n: 3, to: 2, cause: { signal: "tail", value: 40, usual: 20, threshold: 30 } }),
  d({ id: 2, atMs: t0 - MERGE_MS - 1, kind: "squeeze", n: 3, to: 2 }),
  d({ id: 1, atMs: t0 - 200_000, kind: "learned" }),
];
const rows = decisionRows(newestFirst, name);
assert.deepEqual(rows.map((r) => [r.id, r.steps]), [[6, 1], [3, 3], [2, 1], [1, 1]]);
const hold = rows[1];
assert.equal(hold.atMs, t0 + 9_000);
assert.deepEqual(hold.text, { key: "tuner.decision.holdSteps", params: { count: 3 } });
assert.deepEqual(hold.details, [{ key: "tuner.cause.tail", params: { value: 40, usual: 20 } }]);
assert.ok(has("tuner.decision.holdSteps") && has("tuner.would.holdSteps"));

const mixed = decisionRows([d({ id: 2, atMs: t0 + 1000, kind: "squeeze", n: 2, would: true }), d({ id: 1, atMs: t0, kind: "squeeze", n: 2 })], name);
assert.equal(mixed.length, 2);
const watched = decisionRows([d({ id: 2, atMs: t0 + 1000, kind: "squeeze", n: 2, would: true }), d({ id: 1, atMs: t0, kind: "squeeze", n: 2, would: true })], name);
assert.deepEqual(watched.map((r) => r.text.key), ["tuner.would.holdSteps"]);
assert.equal(decisionRows([d({ id: 2, atMs: t0 + 1000, kind: "ease", n: 1, instanceId: "a", accountId: 1 }), d({ id: 1, atMs: t0, kind: "ease", n: 1, instanceId: "b", accountId: 2 })], name).length, 2);
assert.deepEqual(decisionRows([], name), []);

assert.equal(RAIL_MIN_PX, 1000);
assert.equal(cockpitShape(1000, true), "rail");
assert.equal(cockpitShape(1600, true), "rail");
assert.equal(cockpitShape(999, true), "strip");
assert.equal(cockpitShape(320, true), "strip");
assert.equal(cockpitShape(null, true), "strip");
for (const width of [null, 320, 999, 1000, 1600]) assert.equal(cockpitShape(width, false), "compact");

const sec = (k, over = {}) => ({ at: 1_000_000 + k * 1000, frames: 60, avgMs: 16.7, p99Ms: 20, maxMs: 22, cpuPct: 40, levelSum: 0, ...over });
const steady = Array.from({ length: 70 }, (_, k) => sec(k));
const g = frameGraph(steady, null, false);
assert.equal(g.bars.length, GRAPH_S);
assert.equal(g.bars[0].x, 0);
assert.ok(Math.abs(g.bars[GRAPH_S - 1].x + g.bars[GRAPH_S - 1].w - 100) < 0.01);
assert.deepEqual(g.marks, []);
assert.equal(g.line.match(/M/g).length, 1);
assert.deepEqual(g.guides.map((l) => [l.fps, l.cap]), [[60, false]]);
assert.ok(Math.abs(g.avg - 16.7) < 1e-9);
assert.equal(g.worst, 20);

assert.equal(stutterMs([16.7, 16.7, 16.7]), 50);
assert.equal(stutterMs([40, 40, 40]), 80);
const spiky = steady.map((s, k) => (k === 65 ? { ...s, maxMs: 49 } : k === 66 ? { ...s, maxMs: 120 } : s));
assert.equal(frameGraph(spiky, null, false).marks.length, 1);
const slow = steady.map((s, k) => ({ ...s, avgMs: 40, p99Ms: 60, maxMs: k === 69 ? 81 : k === 68 ? 79 : 45 }));
const slowMarks = frameGraph(slow, null, false).marks;
assert.equal(slowMarks.length, 1);
assert.ok(slowMarks[0] > 98);

const capped = frameGraph(steady, 30, false);
assert.deepEqual(capped.guides.map((l) => [l.fps, l.cap]), [[30, true], [60, false]]);
assert.ok(capped.guides[0].y < capped.guides[1].y);
assert.deepEqual(frameGraph(steady, 60, false).guides.map((l) => [l.fps, l.cap]), [[60, true]]);
assert.equal(frameGraph(steady, 60, false).guides[0].y, g.guides[0].y);
assert.equal(g.guides[0].y, Math.round((100 - (SIXTY_MS / 25) * 100) * 100) / 100);
assert.deepEqual(frameGraph(steady, 5, false).guides.map((l) => l.fps), [5, 60]);
assert.deepEqual(frameGraph([...steady.slice(0, 69), sec(69, { p99Ms: 900, maxMs: 900 })], 2, false).guides.map((l) => l.fps), [60]);

const gap = steady.map((s, k) => (k >= 40 && k < 45 ? { ...s, frames: 0, avgMs: 0, p99Ms: 0, maxMs: 0 } : s));
const gapped = frameGraph(gap, null, false);
assert.equal(gapped.line.match(/M/g).length, 2);
assert.equal(gapped.bars.length, GRAPH_S - 5);
const busy = steady.map((s, k) => ({ ...s, at: 1_000_000 + k * 1600 }));
assert.equal(frameGraph(busy, null, false).line.match(/M/g).length, 1);

const held = steady.map((s, k) => (k >= 50 && k < 60 ? { ...s, levelSum: 4 } : k === 65 ? { ...s, levelSum: 1 } : s));
const bands = frameGraph(held, null, false).bands;
assert.equal(bands.length, 2);
assert.ok(Math.abs(bands[0].w - (10 * 100) / GRAPH_S) < 0.01);

const cpuOnly = steady.map((s) => ({ ...s, frames: 0, avgMs: 0, p99Ms: 0, maxMs: 0, cpuPct: 50 }));
const c = frameGraph(cpuOnly, 30, true);
assert.deepEqual([c.bars.length, c.marks.length, c.guides.length], [0, 0, 0]);
assert.equal(c.avg, 50);
assert.ok(c.line.includes(",50"));
assert.equal(frameGraph([], null, false).avg, null);
assert.equal(frameGraph([], null, false).line, "");

const tail = { signal: "tail", value: 41.4, usual: 20.6, threshold: 31 };
const holds = [
  d({ id: 4, atMs: t0 + 30_000, kind: "ease", n: 1, instanceId: "a", accountId: 1, from: 2, to: 1 }),
  d({ id: 3, atMs: t0 + 20_000, kind: "relapse", n: 1, instanceId: "b", accountId: 2, to: 2, cause: { signal: "hitches", value: 3, usual: 0, threshold: 2 } }),
  d({ id: 2, atMs: t0 + 10_000, kind: "squeeze", n: 3, to: 2, would: true, cause: { signal: "avg", value: 30, usual: 17, threshold: 20 } }),
  d({ id: 1, atMs: t0, kind: "squeeze", n: 3, to: 2, cause: tail }),
];
assert.deepEqual(holdCause(holds, "a"), { key: "tuner.cause.tail", params: { value: 41, usual: 21 } }, "a Watch step or another alt's relapse is not this alt's cause");
assert.equal(holdCause(holds, "b").key, "tuner.cause.hitches");
assert.equal(holdCause([], "a"), null);

assert.deepEqual(tunedTag({ level: 2, cap: 8, exempt: null }), { key: "tuner.tag.held", params: { cap: 8 } });
assert.deepEqual(tunedTag({ level: 1, cap: null, exempt: null }), { key: "tuner.tag.eco", params: {} });
assert.deepEqual(tunedTag({ level: 0, cap: null, exempt: "manual" }), { key: "tuner.exempt.manual", params: {} });
assert.equal(tunedTag({ level: 0, cap: null, exempt: null }), null);
assert.equal(tunedTag(null), null);
assert.ok(has("tuner.tag.held") && has("tuner.tag.eco") && has("tuner.tag.heldHint") && has("tuner.tag.heldWhy") && has("tuner.exemptHint"));
for (const ex of ["held", "foreground", "fullQuality", "loading", "hung", "manual", "refused"]) assert.ok(has(EXEMPT[ex]), `en.json lacks ${EXEMPT[ex]}`);
for (const why of ["noAccess", "off", "noDxgi", "minimized", "loading", "hung"]) assert.ok(has(CLIENT_WHY[why]), `en.json lacks ${CLIENT_WHY[why]}`);

const alt = (over) => ({ instanceId: "a", level: 0, top: 3, cap: null, exempt: null, cost: 6, ...over });
assert.equal(ecoOnly([alt({ top: 1, cost: 2 }), alt({ top: 1, cost: 1, exempt: "foreground" }), alt({ top: 3, exempt: "manual" })]), true);
assert.equal(ecoOnly([alt({ top: 1, cost: 2 }), alt({ top: 2 })]), false, "one alt a cap still binds on");
assert.equal(ecoOnly([alt({ top: 1, cost: null })]), false, "unmeasured is not light");
assert.equal(ecoOnly([alt({ exempt: "held" })]), false);
assert.equal(ecoOnly([alt({ top: 1, cost: 40, exempt: "refused" })]), false, "a refused cap is not a light alt");

const held2 = [alt({ level: 2 }), alt({ level: 1 }), alt({ level: 0 }), alt({ level: 2, exempt: "loading" })];
assert.deepEqual(nowLine({ mode: "auto", phase: "protecting", alts: held2 }), { key: "tuner.now.holding", params: { count: 2 } });
assert.deepEqual(nowLine({ mode: "watch", phase: "protecting", alts: held2 }), { key: "tuner.now.wouldHold", params: { count: 2 } });
assert.equal(nowLine({ mode: "auto", phase: "easing", alts: held2 }).key, "tuner.now.easing");
assert.equal(nowLine({ mode: "watch", phase: "easing", alts: held2 }).key, "tuner.now.wouldEase");
assert.equal(nowLine({ mode: "auto", phase: "protecting", alts: [alt({})] }), null, "nothing held: no count of zero");
assert.deepEqual(nowLine({ mode: "auto", phase: "protecting", alts: [alt({ level: 1, exempt: "refused" })] }), { key: "tuner.now.holding", params: { count: 1 } }, "a refused cap still holds at eco");
for (const phase of ["steady", "learning", "notAlts", "noAlts", "checking", "ramping"]) assert.ok(has(nowLine({ mode: "auto", phase, alts: [] }).key));
for (const phase of ["off", "noMain", "mainNotRunning", "mainHeld", "mainLoading"]) assert.equal(nowLine({ mode: "auto", phase, alts: held2 }), null);
assert.ok(has("tuner.now.ecoOnly") && has("tuner.now.holding") && has("tuner.now.wouldHold") && has("tuner.now.easing") && has("tuner.now.wouldEase"));

for (const phase of ["learning", "steady", "protecting", "easing", "notAlts"]) {
  assert.equal(checkBlock({ phase, cpuOnly: null }), null, `${phase}: a Quick check can start`);
  assert.equal(checkBlock({ phase, cpuOnly: "noAccess" }), "tuner.block.frames", `${phase}: no frame times, no check`);
}
assert.equal(checkBlock({ phase: "checking", cpuOnly: null }), "tuner.block.running");
assert.equal(checkBlock({ phase: "mainHeld", cpuOnly: null }), "tuner.block.mainHeld");
assert.equal(checkBlock({ phase: "noAlts", cpuOnly: null }), "tuner.block.noAlts");
assert.equal(checkBlock({ phase: "off", cpuOnly: null }), "tuner.block.off");
for (const phase of ["noMain", "mainNotRunning", "mainLoading"]) assert.equal(checkBlock({ phase, cpuOnly: null }), "tuner.block.mainGame");
for (const phase of ["off", "noMain", "mainNotRunning", "mainHeld", "mainLoading", "noAlts", "checking"]) assert.ok(has(checkBlock({ phase, cpuOnly: "off" })));
for (const key of ["tuner.roomNone", "tuner.sheet.check", "tuner.sheet.checkText", "tuner.sheet.checkSpot", "tuner.sheet.checkStart", "tuner.sheet.limit", "tuner.sheet.limitText", "tuner.block.frames"]) assert.ok(has(key), `en.json lacks ${key}`);

for (const phase of ["steady", "protecting", "easing", "noAlts"]) {
  assert.equal(rampBlock({ phase, cpuOnly: null }), null, `${phase}: Find my limit can start`);
  assert.equal(rampBlock({ phase, cpuOnly: "noAccess" }), "tuner.block.rampFrames");
}
assert.equal(rampBlock({ phase: "learning", cpuOnly: null }), "tuner.block.learning", "the ramp needs a learned baseline, unlike a Quick check");
assert.equal(rampBlock({ phase: "notAlts", cpuOnly: null }), "tuner.block.learning", "after not-alts the baseline is relearned first");
assert.equal(rampBlock({ phase: "checking", cpuOnly: null }), "tuner.block.measuring");
assert.equal(rampBlock({ phase: "ramping", cpuOnly: null }), "tuner.block.measuring");
assert.equal(checkBlock({ phase: "ramping", cpuOnly: null }), "tuner.block.measuring");
assert.equal(rampBlock({ phase: "off", cpuOnly: null }), "tuner.block.off");
assert.equal(rampBlock({ phase: "mainHeld", cpuOnly: null }), "tuner.block.mainHeld");
for (const phase of ["noMain", "mainNotRunning", "mainLoading"]) assert.equal(rampBlock({ phase, cpuOnly: null }), "tuner.block.mainGame");
for (const phase of ["off", "noMain", "learning", "mainHeld", "checking", "ramping"]) assert.ok(has(rampBlock({ phase, cpuOnly: null })));
assert.ok(has("tuner.block.pick") && has("tuner.block.rampFrames"));

assert.deepEqual(rampKnobs(0, "auto", 2, false), { cap: null, card: null, free: "tuner.sheet.alternateBoth" });
assert.deepEqual(rampKnobs(0, "auto", 2, true), { cap: null, card: null, free: "tuner.sheet.alternateCaps" }, "a bootstrapper: only caps alternate");
assert.deepEqual(rampKnobs(0, "auto", 1, false), { cap: null, card: null, free: "tuner.sheet.alternateCaps" }, "one graphics card: only caps alternate");
assert.deepEqual(rampKnobs(30, "auto", 2, false), { cap: { key: "tuner.sheet.capKept", params: { cap: 30 } }, card: null, free: "tuner.sheet.alternateCards" });
assert.deepEqual(rampKnobs(30, "highPerformance", 2, false), { cap: { key: "tuner.sheet.capKept", params: { cap: 30 } }, card: { key: "tuner.sheet.cardKept", params: {} }, free: null }, "both set: nothing alternates");
assert.deepEqual(rampKnobs(0, "powerSaving", 2, false).free, "tuner.sheet.alternateCaps");
assert.equal(rampKnobs(30, "auto", 1, false).free, null);
for (const key of ["tuner.sheet.alternateBoth", "tuner.sheet.alternateCaps", "tuner.sheet.alternateCards", "tuner.sheet.capKept", "tuner.sheet.cardKept", "tuner.sheet.closeLast", "tuner.sheet.group", "tuner.sheet.accounts", "tuner.sheet.order", "tuner.sheet.target", "tuner.sheet.targetServer", "tuner.sheet.targetGame", "tuner.sheet.time", "tuner.sheet.auto", "tuner.sheet.othersStay", "tuner.sheet.limitStart"]) assert.ok(has(key), `en.json lacks ${key}`);

assert.deepEqual(decisionText(d({ kind: "applied", pick: { fpsCap: 20, gpu: null } }), name), { key: "tuner.decision.applied", params: {} });
assert.deepEqual(
  decisionDetails(d({ kind: "suggested", pick: { fpsCap: 20, gpu: "highPerformance" } }), name),
  [{ key: "tuner.pick.cap", params: { cap: 20 } }, { key: "tuner.pick.laneHighPerformance", params: {} }],
  "a suggestion or a kept pick names what new alts get, not what one launched with",
);
assert.deepEqual(pickLines({ fpsCap: null, gpu: "powerSaving" }), [{ key: "tuner.pick.lanePowerSaving", params: {} }]);
assert.deepEqual(pickLines({ fpsCap: 30, gpu: null }, true), [{ key: "tuner.ramp.cap", params: { cap: 30 } }]);
assert.deepEqual(suggestionWhy({ limit: "ram", savingPct: 23.6, more: 5 }), [
  { key: "tuner.suggest.savingRam", params: { pct: 24 } },
  { key: "tuner.suggest.room", params: { n: 5 } },
]);
assert.equal(suggestionWhy({ limit: "smooth", savingPct: 30, more: 2 })[0].key, "tuner.suggest.savingCpu", "smoothness is CPU-bound");
assert.deepEqual(suggestionWhy({ limit: "cpu", savingPct: 0.2, more: 4 }), [{ key: "tuner.suggest.room", params: { n: 4 } }], "only room gained: no saving line");
for (const limit of ["cpu", "ram", "gpu", "smooth"]) for (const l of suggestionWhy({ limit, savingPct: 40, more: 1 })) assert.ok(has(l.key), `en.json lacks ${l.key}`);
assert.deepEqual(tunedActivity("ramp:smooth:5"), [{ key: "tuner.ramp.smooth", params: { n: 5 } }]);
assert.deepEqual(tunedActivity("pick:20:powerSaving"), [
  { key: "tuner.decision.applied", params: {} },
  { key: "tuner.pick.cap", params: { cap: 20 } },
  { key: "tuner.pick.lanePowerSaving", params: {} },
]);
assert.deepEqual(tunedActivity("pick::highPerformance").map((l) => l.key), ["tuner.decision.applied", "tuner.pick.laneHighPerformance"]);
assert.deepEqual(tunedActivity("pick:30:"), [{ key: "tuner.decision.applied", params: {} }, { key: "tuner.pick.cap", params: { cap: 30 } }]);
for (const odd of [null, "", "ramp:constructor:3", "ramp:smooth", "pick:x:auto", "other"]) assert.deepEqual(tunedActivity(odd), [], `${odd} is unknown`);
for (const key of ["activity.kind.tuned", "tuner.pick.title", "tuner.pick.game", "tuner.pick.removeFor", "tuner.suggest.title", "tuner.suggest.use", "tuner.suggest.notNow", "settings.tunerPicks", "settings.tunerPicksHint", "settings.tunerPicksNone"]) assert.ok(has(key), `en.json lacks ${key}`);

const at = (day, h) => new Date(2026, 11, day, h, 30).getTime();
const days = byDay([{ atMs: at(8, 23) }, { atMs: at(8, 0) }, { atMs: at(7, 23) }, { atMs: at(5, 12) }]);
assert.deepEqual(days.map((x) => [new Date(x.day).getDate(), x.items.length]), [[8, 2], [7, 1], [5, 1]]);
assert.equal(new Date(days[0].day).getHours(), 0);
assert.deepEqual(byDay([]), []);
assert.ok(has("tuner.log") && has("tuner.logTitle") && has("tuner.logEmpty") && has("tuner.logOlder"));

assert.equal(ANNOUNCE_GAP_MS, 10_000);
assert.equal(announceWait(null, 5_000), 0);
assert.equal(announceWait(1_000, 4_000), 7_000);
assert.equal(announceWait(1_000, 11_000), 0);
assert.equal(announceWait(1_000, 60_000), 0);

console.log("tuner: ok");

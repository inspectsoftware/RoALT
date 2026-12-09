import type { FrameSecond } from "../../../bindings/FrameSecond";

export const GRAPH_S = 60;
export const SIXTY_MS = 1000 / 60;
const SPAN_MS = GRAPH_S * 1000;
const SECOND_W = 100 / GRAPH_S;
const STUTTER_TIMES = 2;
const STUTTER_MIN_MS = 50;
const TOP_MIN_MS = 25;
const TOP_MAX_MS = 250;
const HEADROOM = 1.15;
const SAME_GUIDE_MS = 0.5;

type Span = { x: number; w: number };
type Bar = Span & { y: number };
type Guide = { y: number; fps: number; cap: boolean };
export type Graph = {
  line: string;
  bars: Bar[];
  marks: number[];
  bands: Span[];
  guides: Guide[];
  avg: number | null;
  worst: number | null;
};

const median = (xs: number[]) => {
  const s = [...xs].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
};
const mean = (xs: number[]) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : null);
const round = (n: number) => Math.round(n * 100) / 100;

export const stutterMs = (avgMs: number[]) => Math.max(STUTTER_TIMES * median(avgMs), STUTTER_MIN_MS);

export function frameGraph(history: FrameSecond[], cap: number | null, cpu: boolean): Graph {
  const end = history.length ? history[history.length - 1].at : 0;
  const start = end - SPAN_MS;
  const kept = history.filter((s) => s.at > start);
  const left = (s: FrameSecond) => round(((s.at - 1000 - start) / SPAN_MS) * 100);
  const mid = (s: FrameSecond) => round(left(s) + SECOND_W / 2);
  const value = (s: FrameSecond) => (cpu ? s.cpuPct : s.frames >= 2 ? s.avgMs : null);
  const drawn = kept.filter((s) => value(s) !== null);
  const valid = cpu ? [] : drawn;
  const capMs = cap ? 1000 / cap : null;
  const top = cpu ? 100 : Math.min(TOP_MAX_MS, Math.max(TOP_MIN_MS, Math.max(SIXTY_MS, capMs ?? 0, ...valid.map((s) => s.p99Ms)) * HEADROOM));
  const y = (v: number) => round(100 - (Math.min(v, top) / top) * 100);

  let line = "";
  kept.forEach((s, n) => {
    const v = value(s);
    if (v === null) return;
    const prev = kept[n - 1];
    const joined = !!prev && value(prev) !== null && s.at - prev.at <= 2500;
    line += `${joined ? "L" : "M"}${mid(s)},${y(v)}`;
  });

  const bands: Span[] = [];
  kept.forEach((s, n) => {
    if (s.levelSum <= 0) return;
    const x = left(s);
    const last = bands[bands.length - 1];
    if (last && (kept[n - 1]?.levelSum ?? 0) > 0) last.w = round(x + SECOND_W - last.x);
    else bands.push({ x, w: round(SECOND_W) });
  });

  const over = valid.length ? stutterMs(valid.map((s) => s.avgMs)) : Infinity;
  const guides: Guide[] = [];
  if (!cpu && capMs !== null && capMs <= top) guides.push({ y: y(capMs), fps: cap!, cap: true });
  if (!cpu && (capMs === null || Math.abs(capMs - SIXTY_MS) > SAME_GUIDE_MS)) guides.push({ y: y(SIXTY_MS), fps: 60, cap: false });

  return {
    line,
    bars: valid.map((s) => ({ x: left(s), w: round(SECOND_W), y: y(s.p99Ms) })),
    marks: valid.filter((s) => s.maxMs > over).map(mid),
    bands,
    guides,
    avg: mean(drawn.map((s) => value(s)!)),
    worst: valid.length ? Math.max(...valid.map((s) => s.p99Ms)) : null,
  };
}

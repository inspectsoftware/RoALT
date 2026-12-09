import type { FrameSecond } from "../../../bindings/FrameSecond";
import { t } from "../../../i18n";
import { frameGraph } from "./graphMath";

function Swatch({ kind, label }: { kind: string; label: string }) {
  return (
    <span className="frame-graph-key-item">
      <span aria-hidden="true" className={`frame-graph-swatch frame-graph-swatch-${kind}`} />
      {label}
    </span>
  );
}

export function FrameGraph({ history, cap, cpu }: { history: FrameSecond[]; cap: number | null; cpu: boolean }) {
  const g = frameGraph(history, cap, cpu);
  const summary = g.avg === null ? t("tuner.graph.waiting")
    : cpu ? t("tuner.graph.cpuSummary", { avg: Math.round(g.avg) })
    : t("tuner.graph.summary", { avg: Math.round(g.avg), worst: Math.round(g.worst ?? g.avg), n: g.marks.length });
  return (
    <figure className="frame-graph">
      <div className="frame-graph-plot">
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label={summary} data-tip={summary}>
          {g.bands.map((b) => <rect key={b.x} className="frame-graph-band" x={b.x} y={0} width={b.w} height={100} />)}
          {g.guides.map((l) => <line key={l.fps} className="frame-graph-guide" x1={0} x2={100} y1={l.y} y2={l.y} vectorEffect="non-scaling-stroke" />)}
          {g.bars.map((b) => <rect key={b.x} className="frame-graph-bar" x={b.x + 0.2} y={b.y} width={Math.max(0, b.w - 0.4)} height={100 - b.y} />)}
          {g.line && <path className="frame-graph-line" d={g.line} vectorEffect="non-scaling-stroke" />}
          {g.marks.map((x) => <line key={x} className="frame-graph-mark" x1={x} x2={x} y1={0} y2={12} vectorEffect="non-scaling-stroke" />)}
        </svg>
        {g.guides.map((l) => (
          <span key={l.fps} aria-hidden="true" className="frame-graph-tag" style={{ top: `min(${l.y}%, calc(100% - 16px))` }}>
            {l.cap ? t("tuner.graph.cap", { fps: l.fps }) : t("tuner.graph.sixty")}
          </span>
        ))}
        {g.avg === null && <span className="frame-graph-empty">{t("tuner.graph.waiting")}</span>}
      </div>
      <figcaption className="frame-graph-key">
        {cpu ? (
          <Swatch kind="line" label={t("tuner.graph.cpu")} />
        ) : (
          <>
            <Swatch kind="line" label={t("tuner.stage.frameTime")} />
            <Swatch kind="bar" label={t("tuner.graph.p99")} />
            <Swatch kind="mark" label={t("tuner.graph.stutter")} />
          </>
        )}
        {g.bands.length > 0 && <Swatch kind="band" label={t("tuner.graph.held")} />}
      </figcaption>
    </figure>
  );
}

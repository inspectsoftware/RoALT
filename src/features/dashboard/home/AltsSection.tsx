import type { InstanceState } from "../../../api";
import { t } from "../../../i18n";
import { StatusDot } from "../../../ui/Status";
import { STATE_TONE, STATES } from "../../launch/Running";
import { ClientCard } from "../ClientCard";
import { SelectionBar } from "../SelectionBar";
import type { HomeClients } from "./useHomeClients";

const COUNTED: InstanceState[] = ["inGame", "joining", "starting", "disconnected"];

export function AltsSection({ clients: c, headed }: { clients: HomeClients; headed: boolean }) {
  const counts = COUNTED.map((s) => [s, c.shown.filter((i) => i.state === s).length] as const).filter(([, n]) => n > 0);
  return (
    <>
      {headed && (
        <header className="home-alts-head">
          <h2 className="section-title">{t("home.alts")}</h2>
          <span className="tag tabular-nums">{c.shown.length}</span>
          <ul className="home-alts-counts" aria-label={t("home.altsByState")}>
            {counts.map(([s, n]) => (
              <li key={s}>
                <StatusDot tone={STATE_TONE[s]} label={STATES[s][0]} />
                <span className="tabular-nums text-fg">{n}</span>
                <span aria-hidden="true">{STATES[s][0]}</span>
              </li>
            ))}
          </ul>
        </header>
      )}
      <SelectionBar picked={c.picked} onLimits={c.limitPicked} onClose={(i) => c.closeOne(i, false)} onClear={c.clearSel} />
      <span className="sr-only" aria-live="polite">{c.moved}</span>
      {headed && c.shown.length === 0 && <p className="text-fg-2">{t("home.noAlts")}</p>}
      <section ref={c.setGrid} aria-label={headed ? t("home.alts") : t("launch.running.title")} className="home-grid">
        {c.shown.map((i) => <ClientCard key={i.id} {...c.card(i)} />)}
      </section>
    </>
  );
}

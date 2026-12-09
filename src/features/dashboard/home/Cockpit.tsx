import { useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { useQueryClient } from "@tanstack/react-query";
import "./home.css";
import type { AccountSummary, GameInfo, Instance } from "../../../api";
import { qk, useSetSettings, useSettings, useTuner } from "../../../data";
import { fmtList, t } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { Swap } from "../../../ui/motion";
import { useStored } from "../../../ui/stored";
import { Counted } from "../../accounts/AccountsToolbar";
import { EndedPanel } from "../Ended";
import type { HomeTabs } from "../homeLayout";
import { HomeToolbar, type Fold } from "../HomeToolbar";
import { NeedsYou } from "../NeedsYou";
import { Preflight } from "../Preflight";
import { MultiBroken, Trouble } from "../Trouble";
import { AltsSection } from "./AltsSection";
import { MainSlot } from "./MainSlot";
import { MainStage } from "./MainStage";
import { TunerCompact, TunerPanel } from "./TunerPanel";
import { useCockpitShape } from "./useCockpitShape";
import { useHomeClients } from "./useHomeClients";

function useFold(ref: RefObject<HTMLElement | null>) {
  const [fold, setFold] = useState<Fold | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => {
      const w = el.offsetWidth;
      setFold(w < 900 ? 3 : w < 1080 ? 2 : w < 1250 ? 1 : 0);
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [ref]);
  return fold;
}

type StageSize = "full" | "compact" | null;
const STAGE = "roalt.homeStage";
const COMPACT_FROM = 10;

export function Cockpit({ accounts, home, list, running, detailed, setDetailed, extra, lead }: {
  accounts: AccountSummary[];
  home: HomeTabs;
  list: Instance[];
  running: Instance[];
  detailed: boolean;
  setDetailed: (on: boolean) => void;
  extra: ReactNode;
  lead: ReactNode;
}) {
  const settings = useSettings().data;
  const setSettings = useSetSettings();
  const qc = useQueryClient();
  const marked = accounts.find((a) => a.main);
  const status = useTuner().data;
  const staged = !!marked && !!settings && settings.tuner.mode !== "off";
  const tuned = staged && !!status && status.phase !== "off" && status.phase !== "noMain";
  const main = staged ? running.find((i) => i.accountId === marked.id) : undefined;
  const c = useHomeClients({ accounts, home, list, running, detailed, setDetailed, exclude: main?.id ?? null });
  const body = useRef<HTMLDivElement>(null);
  const shape = useCockpitShape(body, tuned);
  const head = useRef<HTMLElement>(null);
  const fold = useFold(head);
  const [stage, setStage] = useStored<StageSize>(STAGE, (s) => (s === "full" || s === "compact" ? s : null), (v) => v ?? "");
  const compact = stage ? stage === "compact" : running.length >= COMPACT_FROM;
  const inGame = running.filter((i) => i.state === "inGame").length;
  const coming = running.some((i) => i.state === "starting" || i.state === "joining" || (i.relaunching && i.state === "disconnected"));
  const games = [...new Set(running.flatMap((i) => (i.state !== "inGame" || i.placeId === null ? [] : [i.placeId])))].map((id) => qc.getQueryData<GameInfo>(qk.game(id))?.name).filter((n): n is string => !!n);
  const sub = [games.length > 0 && t("home.in", { games: fmtList(games) }), settings?.autoRejoin ? t("home.autoRejoinOn") : t("home.autoRejoinOff")].filter(Boolean).join(" ");

  return (
    <>
      <header ref={head} className="home-head">
        <div className="min-w-0 flex-auto">
          <h1 className="page-title relative">
            <Swap k={inGame ? "playing" : coming ? "coming" : "none"}>
              <span>{inGame ? <Counted k="home.playing" n={inGame} /> : coming ? t("home.gettingIn") : t("home.noneInGame")}</span>
            </Swap>
          </h1>
          <p className="page-sub home-sub">
            <span className="truncate" data-tip={sub}>{sub}</span>
            {settings && !settings.autoRejoin && (
              <Button variant="ghost" size="sm" onClick={() => setSettings.mutate({ autoRejoin: true })}>
                {t("launch.multi.turnOn")}
              </Button>
            )}
          </p>
        </div>
        <div className="home-head-end">
          {fold !== null && <HomeToolbar running={running.length} fold={fold} detailed={detailed} onDetailed={c.density} />}
          {extra}
        </div>
      </header>
      {lead}
      <NeedsYou accounts={accounts} />
      <Trouble list={list} byId={c.byId} />
      <MultiBroken />
      <Preflight />
      <div ref={body} className="home-cockpit" data-shape={shape}>
        <div className="home-cockpit-main">
          {main ? (
            <MainStage card={c.card(main)} status={status} compact={compact} onCompact={(on) => setStage(on ? "compact" : "full")} />
          ) : staged && <MainSlot account={marked} alts={c.shown} />}
          {shape === "strip" && <TunerPanel byId={c.byId} shape="strip" />}
          {shape === "compact" && <TunerCompact marked={!!marked} running={accounts.filter((a) => running.some((i) => i.accountId === a.id))} />}
          <AltsSection clients={c} headed={staged} />
          <EndedPanel accounts={accounts} />
        </div>
        {shape === "rail" && (
          <aside className="home-rail">
            <TunerPanel byId={c.byId} shape="rail" />
          </aside>
        )}
      </div>
      {c.overlays}
    </>
  );
}

export function IdleCockpit({ accounts, children }: { accounts: AccountSummary[]; children: ReactNode }) {
  const status = useTuner().data;
  const body = useRef<HTMLDivElement>(null);
  const shape = useCockpitShape(body, !!status && status.phase !== "off" && status.phase !== "noMain");
  const byId = new Map(accounts.map((a) => [a.id, a]));
  return (
    <div ref={body} className="home-cockpit" data-shape={shape}>
      <div className="home-cockpit-main">
        {children}
        {shape === "strip" && <TunerPanel byId={byId} shape="strip" />}
        <EndedPanel accounts={accounts} />
      </div>
      {shape === "rail" && (
        <aside className="home-rail">
          <TunerPanel byId={byId} shape="rail" />
        </aside>
      )}
    </div>
  );
}

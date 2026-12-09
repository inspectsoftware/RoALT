import { useEffect, useState, type ReactNode } from "react";
import "./dashboard.css";
import { asError, type AccountSummary, type Favourite } from "../../api";
import { useInstances, useSettings } from "../../data";
import { t } from "../../i18n";
import { Skeleton } from "../../ui/Bits";
import { Button } from "../../ui/Button";
import { friendly } from "../../ui/Toast";
import { isRunning } from "../launch/Running";
import { AccountTabs } from "./AccountTabs";
import { AwayCard } from "./AwayCard";
import { cardFlex } from "./ClientCard";
import { EndedPanel } from "./Ended";
import { Cockpit, IdleCockpit } from "./home/Cockpit";
import { NewsStrip } from "./home/NewsStrip";
import { useHomeDetailed, type HomeTabs } from "./homeLayout";
import { HomeToolbar } from "./HomeToolbar";
import { NeedsYou } from "./NeedsYou";
import { MultiBroken, Trouble } from "./Trouble";
import { Welcome } from "./Welcome";

function useLate(on: boolean, ms: number) {
  const [late, setLate] = useState(false);
  useEffect(() => {
    if (!on) return setLate(false);
    const timer = setTimeout(() => setLate(true), ms);
    return () => clearTimeout(timer);
  }, [on, ms]);
  return late;
}

function Loading({ detailed, staged }: { detailed: boolean; staged: boolean }) {
  return (
    <div aria-busy="true" className="flex flex-col gap-6">
      <span role="status" className="sr-only">{t("common.loading")}</span>
      <div className="flex flex-col gap-2">
        <Skeleton width={240} height={24} />
        <Skeleton width={320} height={14} />
      </div>
      {staged && <span aria-hidden="true" className="skel block home-stage-skel rounded-[10px]" />}
      <div className="home-grid">
        {[0, 1, 2].map((n) => (
          <div key={n} className="panel home-card" style={cardFlex(undefined, detailed)}>
            <span aria-hidden="true" className="skel block aspect-video rounded-[10px]" />
            {detailed && (
              <div className="home-info">
                <Skeleton width="55%" height={14} />
                <Skeleton width="35%" height={12} />
              </div>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}

function LoadError({ error, busy, onRetry }: { error: unknown; busy: boolean; onRetry: () => void }) {
  return (
    <div role="alert" className="notice" data-tone="attention">
      <p className="alert flex-[1_1_240px] min-w-0">{friendly(asError(error))}</p>
      <Button size="md" icon="refresh" busy={busy} onClick={onRetry}>
        {t("common.tryAgain")}
      </Button>
    </div>
  );
}

function Overview({ accounts, home, extra, onAdd, onImport, onAccounts, onPickFavourite }: {
  accounts: AccountSummary[];
  home: HomeTabs;
  extra: ReactNode;
  onAdd: () => void;
  onImport: () => void;
  onAccounts: () => void;
  onPickFavourite?: (f: Favourite) => void;
}) {
  const instances = useInstances();
  const tunerOn = useSettings().data?.tuner.mode !== "off";
  const [detailed, setDetailed] = useHomeDetailed();
  const late = useLate(instances.isPending, 150);
  const failed = instances.isError && <LoadError error={instances.error} busy={instances.isFetching} onRetry={() => void instances.refetch()} />;
  if (!instances.data) return failed || (late ? <Loading detailed={detailed} staged={tunerOn && accounts.some((a) => a.main)} /> : null);
  const list = instances.data;
  const running = list.filter(isRunning);
  const byId = new Map(accounts.map((a) => [a.id, a]));
  const lead = (
    <>
      <NewsStrip onAll={() => home.setActive("news")} />
      <AwayCard accounts={accounts} />
      {failed}
    </>
  );
  if (running.length > 0) return <Cockpit accounts={accounts} home={home} list={list} running={running} detailed={detailed} setDetailed={setDetailed} extra={extra} lead={lead} />;
  const welcome = (
    <Welcome
      accounts={accounts}
      toolbar={<HomeToolbar running={0} fold={0} detailed={detailed} onDetailed={setDetailed} />}
      extra={extra}
      notice={
        <>
          {lead}
          <NeedsYou accounts={accounts} />
          <Trouble list={list} byId={byId} />
          <MultiBroken />
        </>
      }
      onAdd={onAdd}
      onImport={onImport}
      onAccounts={onAccounts}
      onPickFavourite={onPickFavourite}
    />
  );
  if (tunerOn && accounts.some((a) => a.main) && accounts.some((a) => a.status === "valid")) return <IdleCockpit accounts={accounts}>{welcome}</IdleCockpit>;
  return (
    <>
      {welcome}
      <EndedPanel accounts={accounts} />
    </>
  );
}

export function DashboardView({ accounts, home, onAdd, onImport, onAccounts, onPickFavourite }: {
  accounts: AccountSummary[];
  home: HomeTabs;
  onAdd: () => void;
  onImport: () => void;
  onAccounts: () => void;
  onPickFavourite?: (f: Favourite) => void;
}) {
  return (
    <main className="scroll flex-1 min-w-0 page flex flex-col gap-6">
      <AccountTabs accounts={accounts} home={home} onAdd={onAdd}>
        {(extra) => <Overview accounts={accounts} home={home} extra={extra} onAdd={onAdd} onImport={onImport} onAccounts={onAccounts} onPickFavourite={onPickFavourite} />}
      </AccountTabs>
    </main>
  );
}

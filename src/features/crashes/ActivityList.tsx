import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";

import { api, type ActivityEvent, type ActivityKind, type CrashKind } from "../../api";
import { qk, useAccounts, useActivity } from "../../data";
import { fmtDate, t } from "../../i18n";
import { Skeleton } from "../../ui/Bits";
import { Button } from "../../ui/Button";
import { Select } from "../../ui/Field";
import { accountName, ago, Avatar } from "../accounts/shared";
import { Problem } from "../browse/Native";
import { exportCsv } from "./exportCsv";
import { tunedActivity } from "../dashboard/home/decisionText";
import { ACTIVITY_KINDS, CRASH_KINDS } from "./kinds";

const PAGE = 100;

const detailOf = (e: ActivityEvent) => {
  if (e.kind === "restart" && e.detail && e.detail in CRASH_KINDS) return t(CRASH_KINDS[e.detail as CrashKind]);
  if (e.kind === "held") return t(e.detail === "on" ? "common.on" : "common.off");
  if (e.kind === "closed" && e.detail === "timer") return t("activity.closedTimer");
  if (e.kind === "closed" && e.detail === "memory") return t("activity.closedMemory");
  if (e.kind === "closed" && e.detail === "tuner") return t("activity.closedTuner");
  if (e.kind === "tuned") return tunedActivity(e.detail).map((l) => t(l.key, l.params)).join(" · ") || e.detail;
  return e.detail;
};

export function ActivityList() {
  const qc = useQueryClient();
  const accounts = useAccounts().data ?? [];
  const activity = useActivity();
  const [only, setOnly] = useState("");
  const [kind, setKind] = useState<ActivityKind | "">("");
  const [shown, setShown] = useState(PAGE);

  const byId = new Map(accounts.map((a) => [a.id, a]));
  const all = activity.data ?? [];
  const had = accounts.filter((a) => all.some((e) => e.accountId === a.id));
  const kinds = (Object.keys(ACTIVITY_KINDS) as ActivityKind[]).filter((k) => all.some((e) => e.kind === k));
  const picked = had.some((a) => String(a.id) === only) ? only : "";
  const rows = all.filter((e) => (!picked || String(e.accountId) === picked) && (!kind || e.kind === kind));
  const pick = <T,>(set: (v: T) => void) => (v: T) => {
    set(v);
    setShown(PAGE);
  };

  return (
    <>
      <header className="crashes-head">
        <div className="crashes-bar">
          <p className="page-sub flex-1 min-w-0">{t("activity.lead")}</p>
          <span className="flex flex-wrap gap-2">
            {all.length > 0 && (
              <Button icon="download" data-tip={t("activity.csvHint")} onClick={() => void exportCsv("RoALT-activity", api.activityExport)}>
                {t("common.exportCsv")}
              </Button>
            )}
            <Button icon="refresh" busy={activity.isFetching} onClick={() => void qc.invalidateQueries({ queryKey: qk.activity })}>
              {t("ui.refresh")}
            </Button>
          </span>
        </div>
        {all.length > 0 && (
          <div className="crashes-bar">
            <Select
              aria-label={t("crashes.kind")}
              className="crashes-select"
              value={kind}
              onChange={pick<string>((v) => setKind(v as ActivityKind | ""))}
              options={[{ value: "", label: t("crashes.allKinds") }, ...kinds.map((k) => ({ value: k, label: t(ACTIVITY_KINDS[k]) }))]}
            />
            {had.length > 1 && (
              <Select
                aria-label={t("monitor.account")}
                className="crashes-select"
                value={picked}
                onChange={pick(setOnly)}
                options={[{ value: "", label: t("common.allAccounts") }, ...had.map((a) => ({ value: String(a.id), label: accountName(a) }))]}
              />
            )}
          </div>
        )}
      </header>

      {activity.error ? (
        <Problem error={activity.error} onRetry={() => void activity.refetch()} />
      ) : !activity.data ? (
        <Skeleton width="100%" height={180} />
      ) : rows.length === 0 ? (
        <div className="empty">
          <p className="font-semibold text-fg">{t("crashes.emptyTitle")}</p>
          <p>{t(all.length ? "crashes.emptyFiltered" : "activity.emptyText")}</p>
        </div>
      ) : (
        <ul className="panel activity-list">
          {rows.slice(0, shown).map((e) => {
            const a = e.accountId === null ? undefined : byId.get(e.accountId);
            return (
              <li key={e.id} className="activity-row">
                <span className="meta tabular-nums" data-tip={ago(e.at)} tabIndex={0}>
                  {fmtDate(e.at, { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })}
                </span>
                <span className="crashes-who">
                  {a ? (
                    <>
                      <Avatar account={a} size={20} />
                      <span className="truncate">{accountName(a)}</span>
                    </>
                  ) : (
                    e.accountId === null && <span className="truncate">{t("activity.allClients")}</span>
                  )}
                </span>
                <span className="font-medium">{t(ACTIVITY_KINDS[e.kind])}</span>
                {e.detail && <span className="mono text-xs text-fg-2 break-words selectable min-w-0">{detailOf(e)}</span>}
              </li>
            );
          })}
        </ul>
      )}
      {rows.length > shown && (
        <Button size="md" variant="ghost" className="self-start mt-3" onClick={() => setShown((n) => n + PAGE)}>
          {t("market.more", { shown, total: rows.length })}
        </Button>
      )}
    </>
  );
}

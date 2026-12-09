import { useInfiniteQuery } from "@tanstack/react-query";
import { api, asError } from "../../../api";
import { qk } from "../../../data";
import { fmtClock, fmtDate, fmtList, t } from "../../../i18n";
import { Skeleton } from "../../../ui/Bits";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { friendly } from "../../../ui/Toast";
import { byDay, decisionRows, type Line } from "./decisionText";

const PAGE = 50;
const say = (l: Line) => t(l.key, l.params);

function Log({ name }: { name: (accountId: number | null) => string }) {
  const log = useInfiniteQuery({
    queryKey: qk.tunerLog,
    queryFn: ({ pageParam }) => api.tunerLog(pageParam, PAGE),
    initialPageParam: null as number | null,
    getNextPageParam: (last) => (last.length < PAGE ? undefined : last[last.length - 1].id),
  });
  if (log.isError) return <p className="dlg-body alert">{friendly(asError(log.error))}</p>;
  if (!log.data) return <div className="dlg-body"><Skeleton width="100%" height={120} /></div>;
  const days = byDay(decisionRows(log.data.pages.flat(), name, fmtList));
  if (!days.length) return <p className="dlg-body text-fg-2">{t("tuner.logEmpty")}</p>;
  return (
    <div className="dlg-body scroll flex flex-col gap-4 max-h-[60vh]">
      {days.map(({ day, items }) => (
        <section key={day} className="flex flex-col gap-1.5">
          <h3 className="section-title">{fmtDate(day, { weekday: "long", day: "numeric", month: "long" })}</h3>
          <ol className="tuner-list">
            {items.map((r) => {
              const detail = r.details.map(say).join(" · ");
              return (
                <li key={r.id} className="tuner-log-row" data-would={r.would || undefined}>
                  <time className="tuner-row-time tabular-nums" dateTime={new Date(r.atMs).toISOString()}>{fmtClock(r.atMs)}</time>
                  <span className="min-w-0">
                    <span className="block">{say(r.text)}</span>
                    {detail && <span className="block text-fg-3 text-[12px]">{detail}</span>}
                  </span>
                </li>
              );
            })}
          </ol>
        </section>
      ))}
      {log.hasNextPage && (
        <Button size="sm" variant="ghost" className="self-start" busy={log.isFetchingNextPage} onClick={() => !log.isFetchingNextPage && void log.fetchNextPage()}>
          {t("tuner.logOlder")}
        </Button>
      )}
    </div>
  );
}

export function TunerLogDialog({ open, onClose, name }: { open: boolean; onClose: () => void; name: (accountId: number | null) => string }) {
  return (
    <Dialog open={open} onClose={onClose} title={t("tuner.logTitle")} width={560}>
      {open && <Log name={name} />}
      <div className="dlg-foot">
        <Button onClick={onClose} data-autofocus>{t("common.close")}</Button>
      </div>
    </Dialog>
  );
}

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import type { AccountSummary } from "../../../api";
import { useGroups, usePresence, useSettings } from "../../../data";
import { isRtl, t } from "../../../i18n";
import { Chip } from "../../../ui/Bits";
import { Button } from "../../../ui/Button";
import { whenIdle } from "../../../ui/idle";
import { Collapse, riseIn, useFreshItems } from "../../../ui/motion";
import { matches, type Picks } from "./picks";
import { Search } from "./Search";
import { Tile } from "./Tile";
import { usePlayAccountMenu } from "../usePlayAccountMenu";

const PAGE = 120;

const firstDrawn = () => Math.min(PAGE, Math.ceil(innerHeight / 60) * Math.max(2, Math.floor(innerWidth / 480)));

export function Tiles({
  accounts,
  picked,
  onPicked,
  label,
  onAdd,
  onAccounts,
  className = "",
}: Picks & { onAdd: () => void; onAccounts: () => void; className?: string }) {
  const groups = useGroups().data ?? [];
  const protect = useSettings().data?.protectMain !== false;
  const { live, setAt, menu } = usePlayAccountMenu(accounts, picked, onPicked);
  const [q, setQ] = useState("");
  const [group, setGroup] = useState<number | null>(null);
  const [focusId, setFocusId] = useState<number | null>(null);
  const [cascading, setCascading] = useState(false);
  const grid = useRef<HTMLDivElement>(null);
  const anchor = useRef<number | null>(null);

  const can = (a: AccountSummary) => a.status === "valid" && !live.has(a.id);
  const validIds = accounts
    .filter(can)
    .map((a) => a.id)
    .sort((x, y) => x - y);
  const presence = usePresence(validIds.slice(0, 100)).data;
  const needle = q.trim().toLowerCase();
  const shown = accounts.filter(
    (a) => (group === null || a.groupIds.includes(group)) && (!needle || matches(a, needle)),
  );
  const has = new Set(picked);
  const mainId = protect ? (accounts.find((a) => a.main)?.id ?? null) : null;
  const pool = shown.filter(can).map((a) => a.id);
  const all = pool.filter((id) => id !== mainId);
  const allPicked = all.length > 0 && all.every((id) => has.has(id));
  const mainLeft = allPicked && mainId !== null && pool.includes(mainId) && !has.has(mainId);
  const count = accounts.filter((a) => a.status === "valid" && has.has(a.id)).length;

  const add = (ids: number[]) => onPicked([...new Set([...picked.filter((id) => !live.has(id)), ...ids])]);
  const selectAll = () => {
    add(all);
    setCascading(true);
  };
  const clear = () => onPicked(picked.filter((id) => !shown.some((a) => a.id === id)));
  const toggle = (a: AccountSummary, range: boolean) => {
    if (a.status === "valid" && live.has(a.id)) {
      anchor.current = null;
      return onPicked(has.has(a.id) ? picked.filter((id) => id !== a.id) : [a.id]);
    }
    if (!can(a)) return;
    const from = range && anchor.current !== null ? shown.findIndex((x) => x.id === anchor.current) : -1;
    const to = shown.indexOf(a);
    const ids =
      from < 0
        ? [a.id]
        : shown
            .slice(Math.min(from, to), Math.max(from, to) + 1)
            .filter(can)
            .map((x) => x.id);
    anchor.current = a.id;
    if (has.has(a.id)) onPicked(picked.filter((id) => !ids.includes(id)));
    else add(ids);
  };
  const latest = useRef({ toggle, accounts });
  latest.current = { toggle, accounts };
  const onToggle = useCallback((id: number, range: boolean) => {
    const a = latest.current.accounts.find((x) => x.id === id);
    if (a) latest.current.toggle(a, range);
  }, []);
  const onFocusId = useCallback((id: number) => setFocusId(id), []);
  const windowKey = `${needle}\n${group}`;
  const [win, setWin] = useState(() => ({ key: windowKey, n: firstDrawn() }));
  const limit = win.key === windowKey ? win.n : PAGE;
  const visible = shown.length > limit ? shown.slice(0, limit) : shown;
  const focusable = visible.some((a) => a.id === focusId) ? focusId : visible[0]?.id;
  const more = useRef<HTMLDivElement>(null);
  const filling = limit < PAGE && visible.length < shown.length;
  useEffect(() => {
    if (!filling) return;
    return whenIdle(() => setWin({ key: windowKey, n: PAGE }), 300);
  }, [filling, windowKey]);
  useEffect(() => {
    const el = more.current;
    if (!el) return;
    const io = new IntersectionObserver(
      (entries) =>
        entries.some((e) => e.isIntersecting) && setWin({ key: windowKey, n: limit < PAGE ? PAGE : limit + PAGE }),
      { root: grid.current, rootMargin: "600px" },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [windowKey, limit, visible.length < shown.length]);
  const keys = (e: KeyboardEvent<HTMLDivElement>) => {
    const tiles = [...e.currentTarget.querySelectorAll<HTMLElement>("[data-tile]")];
    const at = tiles.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") {
      e.preventDefault();
      selectAll();
      return;
    }
    if (e.key === " " && e.shiftKey) {
      e.preventDefault();
      toggle(shown[at], true);
      return;
    }
    const row = tiles.findIndex((el) => el.offsetTop > tiles[0].offsetTop);
    const cols = row < 0 ? tiles.length : row;
    const fwd = isRtl() ? -1 : 1;
    const next = (
      {
        ArrowRight: at + fwd,
        ArrowLeft: at - fwd,
        ArrowDown: at + cols,
        ArrowUp: at - cols,
        Home: 0,
        End: tiles.length - 1,
      } as Record<string, number>
    )[e.key];
    if (next === undefined || next < 0 || next >= tiles.length) return;
    e.preventDefault();
    tiles[next].focus();
  };

  useEffect(() => {
    if (!cascading) return;
    const timer = setTimeout(() => setCascading(false), 600);
    return () => clearTimeout(timer);
  }, [cascading]);
  useLayoutEffect(() => {
    if (!filling) return;
    const end = more.current?.getBoundingClientRect().top;
    const bottom = grid.current?.getBoundingClientRect().bottom;
    if (end !== undefined && bottom !== undefined && end < bottom) setWin({ key: windowKey, n: PAGE });
  });
  const fresh = useFreshItems(shown.map((a) => a.id));
  useLayoutEffect(() => {
    fresh.forEach((id, i) => {
      const el = grid.current?.querySelector(`[data-id="${id}"]`);
      if (el) riseIn(el, i);
    });
  }, [fresh.join()]);

  if (!accounts.length)
    return (
      <div className="flex flex-wrap items-center gap-3.5">
        <p className="flex-[1_1_240px] text-fg-2">{t("launch.noAccounts")}</p>
        <Button variant="primary" icon="plus" onClick={onAdd}>
          {t("accounts.add.title")}
        </Button>
      </div>
    );
  const usedGroups = groups.filter((g) => accounts.some((a) => a.groupIds.includes(g.id)));
  return (
    <div className={`flex flex-col gap-3 min-h-0 ${className}`}>
      {accounts.every((a) => a.status !== "valid") && (
        <div className="notice">
          <p className="flex-[1_1_240px] min-w-0 text-fg-2">{t("home.signedOutLead")}</p>
          <Button size="md" onClick={onAccounts}>
            {t("app.nav.accounts")}
          </Button>
        </div>
      )}
      <Search value={q} onChange={setQ} find />
      {usedGroups.length > 0 && (
        <div role="group" aria-label={t("accounts.groups.title")} className="flex flex-wrap gap-1.5">
          <Chip small pressed={group === null} onClick={() => setGroup(null)}>
            {t("accounts.filter.all")}
          </Chip>
          {usedGroups.map((g) => (
            <Chip
              key={g.id}
              small
              pressed={group === g.id}
              dot={g.color ?? undefined}
              count={accounts.filter((a) => a.groupIds.includes(g.id)).length}
              onClick={() => setGroup(group === g.id ? null : g.id)}
            >
              {g.name}
            </Chip>
          ))}
        </div>
      )}
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 min-h-[var(--h-md)]">
        <span className="text-[13px] text-fg-2" aria-live="polite">
          {t("launch.pickedOfValid", { picked: count, count: validIds.length })}
        </span>
        {pool.length > 1 && (
          <Button variant="ghost" size="md" onClick={allPicked ? clear : selectAll}>
            {allPicked ? t("launch.clear") : t("launch.selectAll")}
          </Button>
        )}
      </div>
      <Collapse open={mainLeft}>
        <p className="text-[13px] text-fg-3">{t("accounts.mainSkipped")}</p>
      </Collapse>
      {shown.length === 0 ? (
        <div className="flex flex-wrap items-center gap-3">
          <p className="text-fg-2">{t("accounts.noMatch")}</p>
          <Button variant="ghost" size="md" onClick={() => (setQ(""), setGroup(null))}>
            {t("launch.clear")}
          </Button>
        </div>
      ) : (
        <div
          ref={grid}
          role="group"
          aria-label={label}
          className={`scroll grid gap-3 min-h-0 p-1 -m-1 ${cascading ? "launch-cascade" : ""}`}
          style={{ gridTemplateColumns: "repeat(auto-fill, minmax(min(240px, 100%), 1fr))" }}
          onKeyDown={keys}
        >
          {visible.map((a, i) => (
            <Tile
              key={a.id}
              account={a}
              on={a.status === "valid" && has.has(a.id)}
              can={a.status === "valid"}
              live={live.has(a.id)}
              focusable={a.id === focusable}
              presence={presence?.get(a.id)}
              i={i}
              onMenu={setAt}
              onToggle={onToggle}
              onFocusId={onFocusId}
            />
          ))}
          {visible.length < shown.length && <div ref={more} aria-hidden="true" className="col-span-full h-px" />}
        </div>
      )}
      {menu}
    </div>
  );
}

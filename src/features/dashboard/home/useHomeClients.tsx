import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { api, type AccountSummary, type Instance } from "../../../api";
import { useSettings } from "../../../data";
import { overlayOpen } from "../../../ui/a11y";
import { DUR, riseIn, STAGGER, staggerDelay, useFlip, useFreshItems } from "../../../ui/motion";
import { toastError } from "../../../ui/Toast";
import { useNow } from "../../launch/Running";
import { clientName, type CardActions, type GripProps } from "../ClientCard";
import { ClientMenu, closeKey, type MenuAt } from "../ClientMenu";
import { homeSorted, reordered, useHomeSizes, type HomeTabs } from "../homeLayout";
import { LimitsDialog } from "../LimitsDialog";
import { usePreviewFps } from "../previewFps";
import { pick, pruned } from "../selection";
import { useGridDrag } from "../useGridDrag";

export function useHomeClients({ accounts, home, list, running, detailed, setDetailed, exclude }: {
  accounts: AccountSummary[];
  home: HomeTabs;
  list: Instance[];
  running: Instance[];
  detailed: boolean;
  setDetailed: (on: boolean) => void;
  exclude: string | null;
}) {
  const settings = useSettings().data;
  const [sizes, setSize] = useHomeSizes();
  const [fps] = usePreviewFps();
  const now = useNow(30_000);
  const byId = new Map(accounts.map((a) => [a.id, a]));
  const nameOf = (i: Instance) => clientName(i, byId.get(i.accountId));
  const excludedAccount = running.find((i) => i.id === exclude)?.accountId;
  const shown = homeSorted(running.filter((i) => i.id !== exclude), home.order);
  const ids = shown.map((i) => i.id);
  const grid = useRef<HTMLElement | null>(null);
  const hold = useFlip(grid, { key: ids.join() });
  const drag = useGridDrag((from, over) => {
    hold();
    home.setOrder(reordered(home.order, shown.map((i) => i.accountId), from, over));
  });
  const setGrid = useCallback((el: HTMLElement | null) => void (grid.current = drag.grid.current = el), [drag.grid]);
  const [menu, setMenu] = useState<MenuAt | null>(null);
  const closeMenu = useCallback(() => setMenu(null), []);
  // The popover's light dismiss already closed it on this press.
  const openMenu = (at: MenuAt) => setMenu((m) => (at.beside !== undefined && m?.from === at.from ? null : at));
  const [limitsFor, setLimitsFor] = useState<string | null>(null);
  const [closingOne, setClosingOne] = useState<ReadonlySet<string>>(new Set());
  const [sel, setSel] = useState<ReadonlySet<string>>(new Set());
  const anchor = useRef<string | null>(null);
  const live = pruned(sel, ids);
  const picked = shown.filter((i) => live.has(i.id));
  const [limitsAlso, setLimitsAlso] = useState<string[]>([]);
  const afkOn = settings?.antiAfk.enabled ?? false;
  const limited = list.find((i) => i.id === limitsFor);

  const fresh = useFreshItems(ids);
  const painted = useRef(false);
  useLayoutEffect(() => {
    const tiles = [...(grid.current?.children ?? [])] as HTMLElement[];
    const rise = painted.current ? tiles.filter((el) => fresh.includes(el.dataset.id!)) : tiles.length <= STAGGER.listLimit ? tiles : [];
    painted.current = true;
    rise.forEach((el, n) => riseIn(el, n));
    if (rise.length) hold(DUR.base + 140 + staggerDelay(rise.length - 1) * 1000);
  }, [ids.join()]);

  const density = (on: boolean) => {
    hold(DUR.base + 140);
    setDetailed(on);
  };
  const was = useRef(detailed);
  useLayoutEffect(() => {
    if (was.current === detailed) return;
    was.current = detailed;
    if (grid.current) riseIn(grid.current);
  }, [detailed]);

  const grip = (name: string): GripProps => {
    const g = drag.grip(name);
    return {
      ...g,
      onPointerUp: (e) => (g.onPointerUp(e), hold()),
      onPointerCancel: () => (g.onPointerCancel(), hold()),
    };
  };
  const clearSel = () => {
    setSel(new Set());
    anchor.current = null;
  };
  const onPick = (id: string, range: boolean) => {
    if (!ids.includes(id)) return;
    setSel(pick(live, ids, id, anchor.current, range));
    if (!range || !ids.includes(anchor.current ?? "")) anchor.current = id;
  };
  const onSize = (accountId: number, width: number | null) => {
    if (accountId !== excludedAccount) setSize(accountId, width);
  };
  const latest = useRef({ onSize, hold, openMenu, onPick, grips: new Map<string, GripProps>() });
  const steady = useRef(new Map<string, GripProps>());
  useLayoutEffect(() => {
    latest.current = { onSize, hold, openMenu, onPick, grips: new Map(shown.map((i) => [i.id, grip(nameOf(i))])) };
    for (const id of steady.current.keys()) if (!latest.current.grips.has(id)) steady.current.delete(id);
  });
  const [actions] = useState<CardActions>(() => {
    const on = (id: string) => latest.current.grips.get(id);
    return {
      size: (accountId, w) => latest.current.onSize(accountId, w),
      sizing: () => latest.current.hold(),
      menu: (at) => latest.current.openMenu(at),
      pick: (id, range) => latest.current.onPick(id, range),
      grip: (id) => {
        let g = steady.current.get(id);
        if (!g) {
          g = {
            onPointerDown: (e) => on(id)?.onPointerDown(e),
            onPointerMove: (e) => on(id)?.onPointerMove(e),
            onPointerUp: (e) => on(id)?.onPointerUp(e),
            onPointerCancel: () => on(id)?.onPointerCancel(),
            onKeyDown: (e) => on(id)?.onKeyDown(e),
          };
          steady.current.set(id, g);
        }
        return g;
      },
    };
  });
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || overlayOpen()) return;
      if (e.target instanceof HTMLElement && e.target.matches("input:not([type=checkbox]):not([type=radio]), textarea, select, [contenteditable]")) return;
      if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "a") {
        e.preventDefault();
        setSel(new Set(ids));
      } else if (e.key === "Escape" && live.size > 0) {
        e.preventDefault();
        clearSel();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
  const limitPicked = () => {
    setLimitsAlso(picked.slice(1).map((i) => i.id));
    setLimitsFor(picked[0].id);
  };
  const closeOne = (i: Instance, force: boolean) => {
    const key = closeKey(i);
    setClosingOne((s) => new Set(s).add(key));
    api.instanceClose(i.id, force).catch((e) => {
      setClosingOne((s) => {
        const next = new Set(s);
        next.delete(key);
        return next;
      });
      toastError(e);
    });
  };

  const overlays = (
    <>
      <ClientMenu at={menu} account={menu ? byId.get(menu.inst.accountId) : undefined} onClose={closeMenu} afkOn={afkOn} closing={closingOne} onLimits={(id) => {
          setLimitsAlso([]);
          setLimitsFor(id);
        }} onCloseClient={closeOne} />
      <LimitsDialog
        instanceId={limitsFor}
        name={limited ? nameOf(limited) : ""}
        alsoIds={limitsAlso}
        onClose={() => {
          setLimitsFor(null);
          setLimitsAlso([]);
        }}
      />
    </>
  );

  const card = (i: Instance) => ({
    inst: i,
    account: byId.get(i.accountId),
    detailed,
    width: i.id === exclude ? undefined : sizes[i.accountId],
    menuOpen: menu?.inst.id === i.id,
    actions,
    closing: closingOne.has(closeKey(i)),
    afkOn,
    fps,
    now,
    selected: live.has(i.id),
  });

  return { byId, shown, picked, card, setGrid, moved: drag.moved, density, limitPicked, closeOne, clearSel, overlays };
}
export type HomeClients = ReturnType<typeof useHomeClients>;

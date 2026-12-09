import { useEffect, useState, type SetStateAction } from "react";
import { api, type AccountSummary, type Instance } from "../../api";
import { json, readStored, useStored, writeStored } from "../../ui/stored";
import type { LaunchActivity } from "../launch/launchQueue";
import { isLive } from "../launch/Running";
import { EMPTY_DRAFT, readDraft, targetText, type Draft } from "../launch/target";

const DETAILED = "roalt.homeDetailed";
const ORDER = "roalt.homeOrder";
const SIZES = "roalt.homeSizes";
const TABS = "roalt.homeTabs";
const SECTIONS = "roalt.sectionOrder";

export type HomeTab = { accountId: number; draft: Draft; status?: "queued" | "launching" | "failed" };
type StoredTab = { accountId: number; text: string };

export function useHomeSizes(): [Record<number, number>, (id: number, width: number | null) => void] {
  const [sizes, setSizes] = useStored(SIZES, (s): Record<number, number> => {
    const v = json(s);
    return v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).filter(([, w]) => typeof w === "number")) : {};
  }, JSON.stringify);
  return [sizes, (id, width) => {
    const next = { ...sizes };
    if (width === null) delete next[id];
    else next[id] = width;
    setSizes(next);
  }];
}

export const useHomeDetailed = () => useStored(DETAILED, (s) => s !== "0", (on) => (on ? "1" : "0"));

const useHomeOrder = () =>
  useStored(ORDER, (s) => {
    const v = json(s);
    return Array.isArray(v) ? v.filter((n): n is number => typeof n === "number") : [];
  }, JSON.stringify);

export function byOrder<T>(list: readonly T[], order: readonly unknown[], key: (x: T) => unknown = (x) => x): T[] {
  const at = new Map(order.map((id, n) => [id, n]));
  const rank = (x: T) => at.get(key(x)) ?? order.length;
  return [...list].sort((a, b) => rank(a) - rank(b));
}

export const homeSorted = <T extends { accountId: number }>(list: T[], order: number[]) => byOrder(list, order, (i) => i.accountId);

export const useSectionOrder = () =>
  useStored(SECTIONS, (s) => {
    const v = json(s);
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  }, JSON.stringify);

export function reordered<T>(order: T[], shown: T[], from: number, over: number): T[] {
  const id = shown[from];
  const ids = [...new Set([...order, ...shown])].filter((x) => x !== id);
  const next = shown.slice(over).find((x) => x !== id);
  const others = shown.filter((x) => x !== id);
  ids.splice(next !== undefined ? ids.indexOf(next) : ids.indexOf(others[others.length - 1]) + 1, 0, id);
  return ids;
}

export function storedText(d: Draft): string {
  const p = d.parsed?.text === d.text ? d.parsed.value : null;
  switch (p?.kind) {
    case "target": {
      const g = p.target;
      const harmless = g.kind === "server" || g.kind === "universe" || g.kind === "followUser" || (g.kind === "place" && !g.launchData);
      return harmless ? targetText(g) : "";
    }
    case "username":
      return `@${p.name}`;
    default:
      return "";
  }
}

function storedTabs(): HomeTab[] {
  const v = json(readStored(TABS));
  if (!Array.isArray(v)) return [];
  return (v as Partial<StoredTab>[])
    .filter((s) => typeof s?.accountId === "number" && typeof s.text === "string")
    .map((s) => ({ accountId: s.accountId!, draft: { ...EMPTY_DRAFT, text: s.text! } }));
}

const unparsed = (d: Draft) => !!d.text.trim() && d.parsed?.text !== d.text;

export type HomeActive = number | "news" | null;

export function useHomeTabs(accounts: AccountSummary[] | undefined) {
  const [tabs, setTabs] = useState(storedTabs);
  const [active, setActive] = useState<HomeActive>(null);
  const [order, setOrder] = useHomeOrder();
  const setDraft = (id: number, f: SetStateAction<Draft>) =>
    setTabs((list) =>
      list.map((tab) => {
        if (tab.accountId !== id) return tab;
        const draft = typeof f === "function" ? f(tab.draft) : f;
        return { ...tab, draft, status: tab.status === "failed" && draft.text !== tab.draft.text ? undefined : tab.status };
      }),
    );

  useEffect(() => {
    if (accounts) setTabs((list) => (list.every((tab) => accounts.some((a) => a.id === tab.accountId)) ? list : list.filter((tab) => accounts.some((a) => a.id === tab.accountId))));
  }, [accounts]);

  useEffect(() => {
    const stale = tabs.filter((tab) => unparsed(tab.draft));
    if (!stale.length) {
      const saved = tabs.map((tab): StoredTab => ({ accountId: tab.accountId, text: storedText(tab.draft) }));
      writeStored(TABS, JSON.stringify(saved));
      return;
    }
    const timer = setTimeout(() => {
      for (const { accountId, draft: { text } } of stale)
        api.targetParse(text).then(
          (value) => setDraft(accountId, (d) => (d.text === text ? { ...d, parsed: { text, value } } : d)),
          () => {},
        );
    }, 150);
    return () => clearTimeout(timer);
  }, [tabs]);

  return {
    tabs,
    order,
    setOrder,
    active: active === "news" || tabs.some((tab) => tab.accountId === active) ? active : null,
    setActive,
    setDraft,
    add: (id: number) => {
      setTabs((list) => (list.some((tab) => tab.accountId === id) ? list : [...list, { accountId: id, draft: EMPTY_DRAFT }]));
      setActive(id);
    },
    close: (id: number) => {
      setTabs((list) => list.filter((tab) => tab.accountId !== id));
      setActive((a) => (a === id ? null : a));
    },
    setStatus: (ids: number[], status: HomeTab["status"]) =>
      setTabs((list) => list.map((tab) => (ids.includes(tab.accountId) ? { ...tab, status } : tab))),
  };
}
export type HomeTabs = ReturnType<typeof useHomeTabs>;

export function readyTabs(tabs: HomeTab[], byId: Map<number, AccountSummary>, instances: Instance[]) {
  return tabs.filter((tab) => {
    const { usable, pending } = readDraft(tab.draft);
    return byId.get(tab.accountId)?.status === "valid" && (usable || pending) && !instances.some((i) => i.accountId === tab.accountId && isLive(i));
  });
}

export function tabLaunch(activity: LaunchActivity | null, accountId: number, live: boolean): HomeTab["status"] {
  const kind = activity?.rows.find((r) => r.accountId === accountId && r.account)?.stage.kind;
  if (kind === "queued") return activity!.done ? undefined : "queued";
  if (kind === "ticket") return "launching";
  return kind === "failed" && !live ? "failed" : undefined;
}

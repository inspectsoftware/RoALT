import { useSyncExternalStore } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { NewsItem, NewsSource } from "../../api";
import { useNews, useRobloxClient, useSettings } from "../../data";
import { t } from "../../i18n";
import { signal } from "../../ui/signal";
import { json, readStored, writeStored } from "../../ui/stored";
import { toastError } from "../../ui/Toast";

export type FeedItem = Omit<NewsItem, "source" | "url"> & { source: NewsSource | "client"; url: string | null; unread: boolean };

export const SOURCE_KEY = { roalt: "news.src.roalt", devforum: "news.src.devforum", newsroom: "news.src.newsroom", client: "news.src.client" } as const;

const SEEN = "roalt.newsSeen";
const KEEP = 400;
const FRESH_MS = 14 * 24 * 60 * 60_000;

let seen: string[] = (() => {
  const v = json(readStored(SEEN));
  return Array.isArray(v) ? v.filter((s): s is string => typeof s === "string") : [];
})();
let seenSet = new Set(seen);
const { subscribe, notify } = signal();

export function markRead(ids: string[]) {
  const fresh = ids.filter((id) => !seenSet.has(id));
  if (!fresh.length) return;
  seen = [...seen, ...fresh].slice(-KEEP);
  seenSet = new Set(seen);
  writeStored(SEEN, JSON.stringify(seen));
  notify();
}

export function openItem(item: FeedItem) {
  markRead([item.id]);
  if (item.url) openUrl(item.url).catch(toastError);
}

const useSeen = () => useSyncExternalStore(subscribe, () => seenSet);

const isFresh = (published: string, now: number) => !published || now - Date.parse(published) < FRESH_MS;

export function useNewsFeed() {
  const on = useSettings().data?.news;
  const news = useNews(on === true);
  const latest = useRobloxClient().data?.latest ?? null;
  const read = useSeen();
  const now = Date.now();
  const unread = (id: string, published: string) => !read.has(id) && isFresh(published, now);
  const items: FeedItem[] = on ? (news.data?.items ?? []).map((i) => ({ ...i, unread: unread(i.id, i.published) })) : [];
  if (latest && on) {
    const id = `client:${latest}`;
    const client: FeedItem = { id, source: "client", title: t("news.clientTitle", { version: latest }), summary: t("news.clientText"), url: null, published: "", version: null, unread: unread(id, "") };
    if (client.unread) items.unshift(client);
    else items.push(client);
  }
  return {
    items,
    unread: items.filter((i) => i.unread).length,
    failed: on ? (news.data?.failed ?? []) : [],
    query: news,
    off: on === false,
  };
}

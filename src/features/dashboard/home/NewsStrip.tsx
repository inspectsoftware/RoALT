import { useState } from "react";
import { t } from "../../../i18n";
import { Button, IconButton } from "../../../ui/Button";
import { Icon } from "../../../ui/Icon";
import { openItem, SOURCE_KEY, useNewsFeed } from "../../news/news";

export function NewsStrip({ onAll }: { onAll: () => void }) {
  const { items, query, off } = useNewsFeed();
  const [at, setAt] = useState(0);
  if (off || query.isError || items.length === 0) return null;
  const sorted = [...items.filter((i) => i.unread), ...items.filter((i) => !i.unread)];
  const n = Math.min(at, sorted.length - 1);
  const item = sorted[n];
  const step = (by: number) => setAt((n + by + sorted.length) % sorted.length);
  return (
    <section className="home-news" aria-label={t("news.tab")}>
      <span className="home-news-label">
        <Icon name="news" size={13} />
        {t(SOURCE_KEY[item.source])}
      </span>
      <button type="button" className="home-news-title" data-unread={item.unread || undefined} data-tip={item.url ? t("news.open") : undefined} onClick={() => openItem(item)}>
        {item.unread && <span className="sr-only">{t("news.unread")}: </span>}
        {item.title}
      </button>
      {sorted.length > 1 && (
        <>
          <span className="home-news-pos">{t("news.position", { n: n + 1, total: sorted.length })}</span>
          <IconButton icon="back" size="sm" label={t("news.prev")} onClick={() => step(-1)} />
          <IconButton icon="back" size="sm" className="home-news-next" label={t("news.next")} onClick={() => step(1)} />
        </>
      )}
      <Button variant="ghost" size="sm" onClick={onAll}>
        {t("news.allNews")}
      </Button>
    </section>
  );
}

import "./home.css";
import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { api } from "../../../api";
import type { LaunchPick } from "../../../bindings/LaunchPick";
import type { SuggestionChoice } from "../../../bindings/SuggestionChoice";
import type { TunerSuggestion } from "../../../bindings/TunerSuggestion";
import { qk, useGame } from "../../../data";
import { t } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { Icon } from "../../../ui/Icon";
import { toastError } from "../../../ui/Toast";
import { pickLines, suggestionWhy, type Line } from "./decisionText";

const say = (lines: Line[]) => lines.map((l) => t(l.key, l.params)).join(" · ");

function useGameName(placeId: number | null, universeId: number) {
  const name = useGame(placeId).data?.name;
  return name ?? (placeId === null ? t("tuner.pick.game", { id: universeId }) : t("dashboard.place", { id: placeId }));
}

export function SuggestionCard({ suggestion: g }: { suggestion: TunerSuggestion }) {
  const qc = useQueryClient();
  const game = useGameName(g.placeId, g.universeId ?? g.placeId);
  const [busy, setBusy] = useState<SuggestionChoice | null>(null);
  const answer = (choice: SuggestionChoice) => {
    setBusy(choice);
    void api
      .tunerSuggestion(g.id, choice)
      .then(() => qc.invalidateQueries({ queryKey: qk.tuner }), toastError)
      .finally(() => setBusy(null));
  };
  const title = t("tuner.suggest.title", { game });
  return (
    <div className="tuner-suggest" role="group" aria-label={title}>
      <p className="tuner-suggest-title">
        <Icon name="bolt" size={15} />
        <span className="min-w-0">{title}</span>
      </p>
      <p>{say(pickLines(g.pick))}</p>
      <p className="text-fg-2">{say(suggestionWhy(g))}</p>
      <span className="tuner-suggest-actions">
        <Button variant="primary" size="sm" busy={busy === "useNew"} disabled={busy !== null} onClick={() => answer("useNew")}>
          {t("tuner.suggest.use")}
        </Button>
        <Button variant="ghost" size="sm" busy={busy === "dismiss"} disabled={busy !== null} onClick={() => answer("dismiss")}>
          {t("tuner.suggest.notNow")}
        </Button>
      </span>
    </div>
  );
}

function PickRow({ pick, onError }: { pick: LaunchPick; onError: (e: unknown) => void }) {
  const qc = useQueryClient();
  const game = useGameName(pick.placeId, pick.universeId);
  const [busy, setBusy] = useState(false);
  const remove = () => {
    setBusy(true);
    void api
      .tunerPickRemove(pick.universeId)
      .then(() => qc.invalidateQueries({ queryKey: qk.tuner }), onError)
      .finally(() => setBusy(false));
  };
  return (
    <li className="tuner-pick">
      <span className="min-w-0">
        <span className="truncate block">{game}</span>
        <span className="text-fg-2">{say(pickLines(pick))}</span>
      </span>
      <Button variant="ghost" size="sm" busy={busy} disabled={busy} aria-label={t("tuner.pick.removeFor", { game })} onClick={remove}>
        {t("common.remove")}
      </Button>
    </li>
  );
}

export function PickList({ picks, onError = toastError }: { picks: readonly LaunchPick[]; onError?: (e: unknown) => void }) {
  if (picks.length === 0) return null;
  return (
    <ul className="tuner-picks" aria-label={t("tuner.pick.title")}>
      {picks.map((p) => (
        <PickRow key={p.universeId} pick={p} onError={onError} />
      ))}
    </ul>
  );
}

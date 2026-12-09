import { useLayoutEffect, useRef, useState } from "react";
import { useQueries, useQueryClient } from "@tanstack/react-query";
import { api, asError, type AccountSummary, type Group, type LaunchTarget, type Profile, type Settings } from "../../api";
import { qk, setAccounts, useAccounts, useFavourites, useGroups, useInstances, useRunAccounts, useSetSettings } from "../../data";
import { fmtList, fmtNum, t, type Key } from "../../i18n";
import { Button } from "../../ui/Button";
import { Segmented } from "../../ui/controls";
import { Select } from "../../ui/Field";
import { Dialog } from "../../ui/Dialog";
import { Icon } from "../../ui/Icon";
import { Collapse, riseIn } from "../../ui/motion";
import { friendly, toast } from "../../ui/Toast";
import { fpsLabel, setPreviewFps, storedFps, type PreviewFps } from "../dashboard/previewFps";
import { AccountPicker } from "../launch/AccountPicker";
import { isLive } from "../launch/Running";
import { FACTS_SHOWN, GPU_LABEL, KEYS, LABELS, named, ownCaps, perClient, PRESETS, same, SHARED, type ProfileKey } from "./presets";

const MODE_NAMES = { d3d11: "Direct3D 11", vulkan: "Vulkan", opengl: "OpenGL" } as const;
const onOff = (on: boolean) => t(on ? "common.on" : "common.off");
const pct = (n: number | null) => (n ? t("settings.percent", { n }) : t("common.off"));
const capitalize = (s: string) => s[0].toUpperCase() + s.slice(1);

function valueText(k: ProfileKey, v: Profile[ProfileKey] | Settings[ProfileKey]): string {
  if (v == null) return "";
  if (typeof v === "string") return t(GPU_LABEL[v]);
  if (typeof v === "boolean") return onOff(v);
  if (typeof v === "number") {
    if (k === "microWidth" || k === "microHeight") return fmtNum(v);
    if (!v) return t("common.off");
    return k === "fpsCap" ? t("dashboard.fps", { fps: v }) : k === "trimEveryMin" ? t("settings.minutes", { n: v }) : t("monitor.mb", { n: fmtNum(v) });
  }
  if ("msaa" in v) {
    const strip = [[v.graySky, "performance.graySky"], [v.noGrass, "performance.noGrass"], [v.lowestFrm, "performance.lowestFrm"], [v.pauseVoxelizer, "performance.pauseVoxelizer"]] as const;
    const parts = [
      v.msaa === "default" ? null : `MSAA ${v.msaa}`,
      v.texture === "default" ? null : `${t("performance.texture")}: ${t(`performance.tex${capitalize(v.texture)}` as Key)}`,
      v.mode === "default" ? null : MODE_NAMES[v.mode],
      ...strip.map(([on, key]) => (on ? t(key) : null)),
    ];
    return parts.filter(Boolean).join(" · ") || t("performance.robloxDefault");
  }
  if ("mb" in v) return `${v.mb ? t("monitor.mb", { n: fmtNum(v.mb) }) : t("common.off")} · ${pct(v.cpuCap)}`;
  const b = v.background;
  const trim = b.trimEveryMin === null ? t("common.default") : b.trimEveryMin ? t("settings.minutesShort", { n: b.trimEveryMin }) : t("common.off");
  return `${onOff(v.enabled)} · ${pct(b.cpuCap)} · ${t("settings.efficiency")} ${onOff(b.eco)} · ${trim}`;
}

export function ReviewDialog({ profile, settings, facts, accounts: preset, onApplied, onClose }: {
  profile: Profile | null;
  settings: Settings;
  facts?: string[];
  accounts?: number[];
  onApplied?: (next: Settings) => void;
  onClose: () => void;
}) {
  const qc = useQueryClient();
  const set = useSetSettings({ quiet: true });
  const accounts = useAccounts().data ?? [];
  const groups = useGroups().data ?? [];
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [base, setBase] = useState(() => ({ settings, accounts, groups, fps: storedFps() }));
  const [shownFor, setShownFor] = useState(profile);
  const [scope, setScope] = useState<"all" | "chosen" | "game">("all");
  const [picked, setPicked] = useState<number[]>([]);
  const [gameKey, setGameKey] = useState("");
  const list = useRef<HTMLDivElement>(null);
  if (shownFor !== profile) {
    setShownFor(profile);
    setBase({ settings, accounts, groups, fps: storedFps() });
    setError(null);
    setScope(preset ? "chosen" : "all");
    setPicked(preset ?? []);
    setGameKey("");
  }
  const s = base.settings;
  const chosen = scope === "chosen";
  const forGame = scope === "game";
  const perAccount = chosen || forGame;
  const live = (useInstances().data ?? []).filter(isLive);
  const livePlaces = [...new Set(live.flatMap((i) => (i.placeId === null ? [] : [i.placeId])))];
  const liveGames = useQueries({ queries: livePlaces.map((placeId) => ({ queryKey: qk.game(placeId), queryFn: () => api.gameInfo(placeId), staleTime: 10 * 60_000, retry: false })) });
  const favourites = useFavourites().data ?? [];
  const games: { value: string; label: string; target: LaunchTarget }[] = [
    ...favourites.filter((f) => !["followUser", "shareLink", "shareLinkV2"].includes(f.target.kind)).map((f) => ({ value: `f${f.id}`, label: f.name, target: f.target })),
    ...livePlaces.map((placeId, i) => ({ value: `p${placeId}`, label: liveGames[i]?.data?.name ?? String(placeId), target: { kind: "place" as const, placeId, launchData: null } })),
  ];
  const game = games.find((g) => g.value === gameKey) ?? games[0];
  const own = profile ? perClient(profile) : {};
  const targets = base.accounts.filter((a) => picked.includes(a.id));
  useLayoutEffect(() => {
    if (profile) list.current?.querySelectorAll("[data-rise]").forEach((el, i) => riseIn(el, i));
  }, [profile, scope]);

  const changes = !profile
    ? []
    : perAccount
      ? KEYS.filter((k) => own[k] != null).map((k) => ({ label: t(LABELS[k]), from: "", to: valueText(k, own[k]) }))
      : KEYS.filter((k) => profile[k] != null && !same(profile[k], s[k])).map((k) => ({ label: t(LABELS[k]), from: valueText(k, s[k]), to: valueText(k, profile[k]) }));
  const fps = profile?.previewFps as PreviewFps | undefined;
  if (!perAccount && fps != null && fps !== base.fps) changes.push({ label: t("dashboard.previewFps"), from: fpsLabel(base.fps), to: fpsLabel(fps) });
  const cap = profile?.fpsCap;
  const looser = (c: number | null) => typeof cap === "number" && !!c && (cap === 0 || c > cap);
  const clearing = forGame ? [] : (chosen ? targets : base.accounts).filter((a) => looser(a.fpsCap));
  if (clearing.length) changes.push({ label: t("performance.accountCaps"), from: ownCaps(clearing), to: t("performance.capsCleared") });
  const clearingGroups = perAccount ? [] : base.groups.filter((g) => looser(g.defaults.fpsCap));
  if (clearingGroups.length) changes.push({ label: t("performance.groupCaps"), from: fmtList(clearingGroups.map((g) => `${g.name} (${g.defaults.fpsCap})`)), to: t("performance.capsCleared") });
  const running = forGame ? [] : live.filter((i) => !chosen || picked.includes(i.accountId));
  const asRun = useRunAccounts() ?? [];
  const reshape = running.filter((i) => i.state === "inGame" && !asRun.find((a) => a.id === i.accountId)?.fullQuality);
  const turnsOn = (accountId: number, k: "tinyOnLaunch" | "minimizeOnLaunch") => {
    const had = base.accounts.find((a) => a.id === accountId)?.profile?.[k];
    return !!profile?.[k] && (chosen ? !(had ?? s[k]) : !s[k] && had == null);
  };
  const makeTiny = reshape.filter((i) => !i.micro && turnsOn(i.accountId, "tinyOnLaunch"));
  const hide = reshape.filter((i) => turnsOn(i.accountId, "minimizeOnLaunch"));
  if (makeTiny.length || hide.length) changes.push({ label: t("performance.runningClients"), from: "", to: t("performance.runningNow") });
  const notes = [...(PRESETS.find((p) => p.profile === profile)?.facts().slice(FACTS_SHOWN) ?? []), ...(facts ?? [])];
  const shared = perAccount && profile ? SHARED.filter((k) => profile[k] != null) : [];
  if (shared.length) notes.push(t("performance.sharedStay", { list: fmtList(shared.map((k) => t(LABELS[k]))) }));
  if (forGame) notes.push(t("performance.ownWins"));
  const nextLaunch = (["fpsCap", "lowGraphics", "lighterRendering", "renderFlags", "gpu"] as const).some((k) => profile?.[k] !== undefined && (chosen || !same(profile[k], s[k])));
  const ready = changes.length > 0 && (!chosen || targets.length > 0) && (!forGame || !!game);

  async function apply() {
    if (!profile || busy || !ready) return;
    setBusy(true);
    setError(null);
    const cleared = new Map<number, AccountSummary>();
    const clearedGroups = new Map<number, Group>();
    try {
      if (forGame) {
        await api.gameRuleSet(game.target, own);
        void qc.invalidateQueries({ queryKey: qk.gameRules });
        toast(t("performance.gameRuleSaved"));
        return onClose();
      }
      if (chosen) {
        for (const a of targets) {
          const saved = await api.accountUpdate(a.id, { profile: { ...own, gpu: own.gpu ?? a.profile?.gpu }, ...(clearing.includes(a) ? { fpsCap: 0 } : {}) });
          cleared.set(saved.id, saved);
        }
      } else {
        const { previewFps, ...patch } = profile;
        const next = await set.mutateAsync(patch);
        onApplied?.(next);
        for (const a of clearing) {
          const saved = await api.accountUpdate(a.id, { fpsCap: 0 });
          cleared.set(saved.id, saved);
        }
        for (const g of clearingGroups) {
          const saved = await api.groupSave({ id: g.id, name: g.name, color: g.color ?? undefined, defaults: { ...g.defaults, fpsCap: null } });
          clearedGroups.set(saved.id, saved);
        }
        if (previewFps != null) setPreviewFps(previewFps as PreviewFps);
      }
      await Promise.allSettled([...makeTiny.map((i) => api.instanceMicro(i.id, true)), ...hide.map((i) => api.instanceShow(i.id, "minimize"))]);
      toast(t(running.length && nextLaunch ? "performance.appliedRelaunch" : "performance.applied"));
      onClose();
    } catch (e) {
      setError(friendly(asError(e)));
    } finally {
      if (cleared.size) setAccounts(qc, (all) => all.map((x) => cleared.get(x.id) ?? x));
      if (clearedGroups.size) qc.setQueryData<Group[]>(qk.groups, (all) => all?.map((x) => clearedGroups.get(x.id) ?? x));
      setBusy(false);
    }
  }

  return (
    <Dialog open={profile !== null} onClose={onClose} title={t("performance.reviewTitle")} width={500}>
      <div className="dlg-body perf-review-body">
        <div ref={list} className="flex flex-col gap-4">
          {base.accounts.length > 0 && (
            <Segmented
              label={t("performance.applyTo")}
              value={scope}
              options={[
                { value: "all", label: t("performance.scopeAll") },
                { value: "chosen", label: t("performance.scopeChosen"), disabled: !named(own) },
                { value: "game", label: t("performance.scopeGame"), disabled: !named(own) || !games.length, title: games.length ? undefined : t("performance.gameRulesHint") },
              ]}
              onChange={setScope}
              className="self-center"
            />
          )}
          {chosen && <AccountPicker variant="list" accounts={base.accounts} picked={picked} onPicked={setPicked} label={t("performance.scopeChosen")} />}
          {forGame && game && <Select aria-label={t("performance.pickGame")} value={game.value} onChange={setGameKey} options={games} />}
          <p className="text-fg-2" data-rise>{t(changes.length ? "performance.reviewIntro" : "performance.profileSame")}</p>
          {changes.length > 0 && (
            <ul className="perf-diff">
              {changes.map((c) => (
                <li key={c.label} data-rise>
                  <span className="perf-diff-label">{c.label}</span>
                  <span className="perf-diff-value mono">
                    {c.from && <span className="text-fg-3">{c.from}</span>}
                    <span className="perf-diff-to">
                      {c.from && <Icon name="back" size={12} className="perf-diff-arrow" />}
                      {c.to}
                    </span>
                  </span>
                </li>
              ))}
            </ul>
          )}
          {notes.length > 0 && (
            <ul className="flex flex-col gap-1 text-[13px] text-fg-2">
              {notes.map((f) => (
                <li key={f} data-rise>{f}</li>
              ))}
            </ul>
          )}
          <Collapse open={!!error}>
            <p role="alert" className="alert text-[13px]">{error}</p>
          </Collapse>
        </div>
      </div>
      <div className="dlg-foot">
        <Button size="md" onClick={onClose} data-autofocus={!changes.length || undefined}>
          {t(changes.length ? "common.cancel" : "common.close")}
        </Button>
        {changes.length > 0 && (
          // aria-disabled: disabled would drop the focus, and leave it nowhere after an error.
          <Button size="md" variant="primary" busy={busy} aria-disabled={busy || !ready || undefined} onClick={() => void apply()} data-autofocus>
            {t("performance.apply")}
          </Button>
        )}
      </div>
    </Dialog>
  );
}

import type { Entry } from "../settings/registry";
import { RANGES } from "../../ui/ranges";

const events = { view: "discord", group: "discord.events" } as const;
const ev = (key: "launch" | "crash" | "hang" | "disconnect" | "restart" | "memRestart" | "breaker" | "batchDone" | "signIn" | "throttle" | "update" | "pc" | "vault" | "tuner", label: Entry["label"], hint: Entry["label"]): Entry => ({
  id: `ev.${key}`,
  place: events,
  label,
  hint,
  field: `discord.${key}`,
  control: { kind: "switch" },
});

const rpcPlace = { view: "discord" } as const;
const rpcOn = (c: { s: { discordPresence: boolean } }) => c.s.discordPresence;

export const DISCORD_ENTRIES: readonly Entry[] = [
  { id: "presence", place: rpcPlace, label: "settings.discord", hint: "discord.presenceShort", more: "settings.discordHint", field: "discordPresence", control: { kind: "switch" }, aliases: ["rpc", "rich presence", "status"] },
  { id: "rpcPreview", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.preview", hint: "discord.rpc.previewHint", control: { kind: "custom" }, aliases: ["rpc", "rich presence", "preview"] },
  { id: "rpcLooks", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.look", hint: "discord.rpc.lookHint", control: { kind: "custom" }, aliases: ["rpc", "rich presence", "preset", "idle", "stealth", "hide"] },
  {
    id: "rpcActivity", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.activity", hint: "discord.rpc.activityHint", field: "discordRpc.activity",
    control: { kind: "select", options: [
      { value: "playing", label: "discord.rpc.asPlaying" },
      { value: "watching", label: "discord.rpc.asWatching" },
      { value: "listening", label: "discord.rpc.asListening" },
      { value: "competing", label: "discord.rpc.asCompeting" },
    ] },
    aliases: ["rpc", "rich presence", "playing", "watching", "listening", "competing", "type"],
  },
  {
    id: "rpcStatusText", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.statusText", hint: "discord.rpc.statusTextHint", field: "discordRpc.statusText",
    control: { kind: "segmented", label: "discord.rpc.statusText", options: [
      { value: "app", label: "discord.rpc.stApp" },
      { value: "details", label: "discord.rpc.stDetails" },
      { value: "state", label: "discord.rpc.stState" },
    ] },
    aliases: ["rpc", "rich presence", "member list", "status"],
  },
  { id: "rpcShowGame", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.showGame", hint: "discord.rpc.showGameHint", field: "discordRpc.showGame", control: { kind: "switch" }, aliases: ["rpc", "rich presence", "game"] },
  { id: "rpcShowCount", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.showCount", hint: "discord.rpc.showCountHint", field: "discordRpc.showCount", control: { kind: "switch" }, aliases: ["rpc", "rich presence", "alts", "count"] },
  { id: "rpcShowElapsed", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.showElapsed", hint: "discord.rpc.showElapsedHint", field: "discordRpc.showElapsed", control: { kind: "switch" }, aliases: ["rpc", "rich presence", "timer", "time"] },
  { id: "rpcShowButtons", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.showButtons", hint: "discord.rpc.showButtonsHint", field: "discordRpc.showButtons", control: { kind: "switch" }, aliases: ["rpc", "rich presence", "buttons", "invite"] },
  { id: "rpcCustomDetails", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.customDetails", hint: "discord.rpc.customHint", field: "discordRpc.customDetails", control: { kind: "text", placeholder: "discord.rpc.autoPlaceholder", size: "lg" }, aliases: ["rpc", "rich presence", "custom", "status", "text", "details"] },
  { id: "rpcCustomState", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.customState", hint: "discord.rpc.customHint", field: "discordRpc.customState", control: { kind: "text", placeholder: "discord.rpc.autoPlaceholder", size: "lg" }, aliases: ["rpc", "rich presence", "custom", "status", "text", "state"] },
  { id: "rpcIdleDetails", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.idleDetails", hint: "discord.rpc.idleHint", field: "discordRpc.idleDetails", control: { kind: "text", placeholder: "discord.rpc.autoPlaceholder", size: "lg" }, aliases: ["rpc", "rich presence", "idle", "custom", "text"] },
  { id: "rpcIdleState", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.idleState", hint: "discord.rpc.idleHint", field: "discordRpc.idleState", control: { kind: "text", placeholder: "discord.rpc.autoPlaceholder", size: "lg" }, aliases: ["rpc", "rich presence", "idle", "custom", "text"] },
  { id: "rpcOnlyInGame", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.onlyInGame", hint: "discord.rpc.onlyInGameHint", field: "discordRpc.onlyInGame", control: { kind: "switch" }, aliases: ["rpc", "rich presence", "hide", "idle", "stealth"] },
  {
    id: "rpcImage", place: rpcPlace, parent: "presence", when: rpcOn, fallback: "presence", label: "discord.rpc.image", hint: "discord.rpc.imageHint", field: "discordRpc.image",
    control: { kind: "segmented", label: "discord.rpc.image", options: [
      { value: "logo", label: "discord.rpc.imgLogo" },
      { value: "game", label: "discord.rpc.imgGame" },
      { value: "custom", label: "discord.rpc.imgCustom" },
      { value: "none", label: "discord.rpc.imgNone" },
    ] },
    aliases: ["rpc", "rich presence", "image", "picture", "icon", "logo"],
  },
  { id: "rpcImageUrl", place: rpcPlace, parent: "presence", when: (c) => rpcOn(c) && c.s.discordRpc.image === "custom", fallback: "rpcImage", label: "discord.rpc.imageUrl", hint: "discord.rpc.imageUrlHint", field: "discordRpc.imageUrl", control: { kind: "text", placeholder: "discord.rpc.linkPlaceholder", size: "lg" }, aliases: ["rpc", "rich presence", "image", "url", "gif"] },
  { id: "rpcImageText", place: rpcPlace, parent: "presence", when: (c) => rpcOn(c) && c.s.discordRpc.image !== "none", fallback: "rpcImage", label: "discord.rpc.imageText", hint: "discord.rpc.customHint", field: "discordRpc.imageText", control: { kind: "text", placeholder: "discord.rpc.autoPlaceholder", size: "lg" }, aliases: ["rpc", "rich presence", "hover", "tooltip"] },
  ...([1, 2] as const).flatMap((n): Entry[] => [
    { id: `rpcButton${n}Label`, place: rpcPlace, parent: "presence", when: (c) => rpcOn(c) && c.s.discordRpc.showButtons, fallback: "rpcShowButtons", label: `discord.rpc.button${n}Label`, hint: "discord.rpc.buttonHint", field: `discordRpc.button${n}Label`, control: { kind: "text", placeholder: "settings.placeholderNone", size: "md" }, aliases: ["rpc", "rich presence", "button", "link"] },
    { id: `rpcButton${n}Url`, place: rpcPlace, parent: "presence", when: (c) => rpcOn(c) && c.s.discordRpc.showButtons, fallback: "rpcShowButtons", label: `discord.rpc.button${n}Url`, field: `discordRpc.button${n}Url`, control: { kind: "text", placeholder: "discord.rpc.linkPlaceholder", size: "lg" }, aliases: ["rpc", "rich presence", "button", "link", "url"] },
  ]),
  { id: "webhook", place: rpcPlace, label: "discord.webhook", control: { kind: "custom" }, aliases: ["url", "channel", "alerts", "notifications"] },
  {
    id: "ping", place: { view: "discord" }, label: "discord.ping", hint: "discord.pingHint", field: "discord.ping",
    control: { kind: "text", placeholder: "settings.placeholderOff", size: "md" }, aliases: ["mention", "notify", "user id", "role"],
  },
  {
    id: "pingLevel", place: { view: "discord" }, label: "discord.pingLevel", hint: "discord.pingLevelHint", field: "discord.pingLevel",
    control: {
      kind: "segmented",
      label: "discord.pingLevel",
      options: [
        { value: "urgent", label: "discord.pingUrgent" },
        { value: "warnings", label: "discord.pingWarnings" },
      ],
    },
    aliases: ["mention", "notify", "severity", "urgent", "warnings"],
  },
  ev("launch", "discord.evLaunch", "discord.evLaunchHint"),
  ev("crash", "discord.evCrash", "discord.evCrashHint"),
  ev("hang", "discord.evHang", "discord.evHangHint"),
  ev("disconnect", "discord.evDisconnect", "discord.evDisconnectHint"),
  ev("signIn", "discord.evSignIn", "discord.evSignInHint"),
  ev("restart", "discord.evRestart", "discord.evRestartHint"),
  ev("memRestart", "discord.evMemRestart", "discord.evMemRestartHint"),
  ev("breaker", "discord.evBreaker", "discord.evBreakerHint"),
  ev("batchDone", "discord.evBatchDone", "discord.evBatchDoneHint"),
  ev("throttle", "discord.evThrottle", "discord.evThrottleHint"),
  ev("update", "discord.evUpdate", "discord.evUpdateHint"),
  ev("pc", "discord.evPc", "discord.evPcHint"),
  ev("vault", "discord.evVault", "discord.evVaultHint"),
  ev("tuner", "discord.evTuner", "discord.evTunerHint"),
  {
    id: "statusSummary", place: events, label: "discord.statusSummary", hint: "discord.statusSummaryHint", field: "discord.statusEveryMin",
    control: { kind: "offOrValue", ...RANGES.statusEveryMin, unit: "settings.unit.minutes", short: "settings.unit.min" }, aliases: ["report", "ram", "cpu"],
  },
  {
    id: "reportAt", place: events, label: "discord.reportAt", hint: "discord.reportAtHint", field: "discord.reportAt",
    control: { kind: "select", options: [{ value: "", label: "common.off" }, ...["06:00", "07:00", "08:00", "09:00", "10:00", "12:00"].map((v) => ({ value: v, label: { text: v } }))] },
    aliases: ["night", "morning", "digest", "report", "away"],
  },
];

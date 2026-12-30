use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::discord::{DiscordEvents, DiscordRpc};
use super::performance::{Adaptive, FlagScope, Gpu, MemThrottle, RenderFlags, TunerSettings};
use super::remote::RemoteSettings;
use super::vault::AutoBackup;

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum WindowLayout {
    #[default]
    Off,
    Fit,
    Tiny,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum WindowTitles {
    #[default]
    Off,
    Alias,
    Username,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum McpAccess {
    #[default]
    Off,
    Read,
    Manage,
    Play,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Launcher {
    #[default]
    Aerozine,
    Roblox,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum TabLayout {
    #[default]
    Top,
    Side,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Theme {
    #[default]
    #[serde(alias = "neon", alias = "bricks")]
    Dark,
    #[serde(alias = "sakura")]
    Light,
    System,
    Custom,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LookBase {
    #[default]
    Dark,
    Light,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Look {
    pub base: LookBase,
    pub colors: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum BackgroundMotion {
    #[default]
    Focused,
    Always,
    Never,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Density {
    #[default]
    Detailed,
    Compact,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    pub theme: Theme,
    pub tab_layout: TabLayout,
    pub accent: String,
    pub look: Look,
    pub corners: u8,
    pub background_dim: u8,
    pub background_motion: BackgroundMotion,
    pub density: Density,
    pub auto_lock_minutes: u32,
    pub lock_on_session_lock: bool,
    pub clipboard_clear_seconds: u32,
    pub cache_minutes: u32,
    pub multi_instance: bool,
    pub protect_shared_login: bool,
    pub launch_delay_ms: u32,
    pub auto_rejoin: bool,
    pub auto_restart_on_crash: bool,
    pub stay_awake: bool,
    pub stuck_detect: bool,
    pub breaker_max: u32,
    pub breaker_window_min: u32,
    pub close_grace_s: u32,
    pub launch_args: String,
    pub close_to_tray: bool,
    pub skip_splash: bool,
    pub seasonal: bool,
    pub protect_main: bool,
    pub mute_on_launch: bool,
    pub window_layout: WindowLayout,
    pub window_titles: WindowTitles,
    pub borderless_windows: bool,
    pub streamer_mode: bool,
    pub launch_monitor: String,
    pub keep_spots: bool,
    pub remember_places: bool,
    pub bootstrapper: String,
    pub client_cpu: u8,
    pub mem_restart_mb: u32,
    pub mem_throttle: MemThrottle,
    pub mem_pressure_close_pct: u8,
    pub trim_every_min: u32,
    pub auto_spread: bool,
    pub fair_cap: bool,
    pub load_shield: bool,
    pub tuner: TunerSettings,
    pub frame_timing: bool,
    pub gpu: Gpu,
    pub adaptive: Adaptive,
    pub bandwidth_kbps: u32,
    pub anti_afk: AntiAfk,
    pub discord: DiscordEvents,
    pub auto_update: bool,
    pub restart_fleet_for_updates: bool,
    pub launcher: Launcher,
    pub aerozine_turbo: bool,
    pub self_update: bool,
    pub discord_presence: bool,
    pub discord_rpc: DiscordRpc,
    pub online_count: bool,
    pub restart_every_h: u32,
    pub close_after_h: u32,
    pub news: bool,
    pub show_sponsor: bool,
    pub sign_in_watch: bool,
    pub refresh_sessions: bool,
    pub mcp_access: McpAccess,
    pub rolimons_values: bool,
    pub minimize_on_launch: bool,
    pub panic_hotkey: String,
    pub toggle_hotkey: String,
    pub tile_hotkey: String,
    pub tiny_hotkey: String,
    pub minimize_hotkey: String,
    pub restore_hotkey: String,
    pub next_client_hotkey: String,
    pub prev_client_hotkey: String,
    pub clean_logs: bool,
    pub fps_cap: u32,
    pub low_graphics: bool,
    pub lighter_rendering: bool,
    pub render_flags: RenderFlags,
    pub custom_flags: BTreeMap<String, String>,
    pub custom_flags_scope: FlagScope,
    pub lock_purchases: bool,
    pub micro_width: u32,
    pub micro_height: u32,
    pub tiny_on_launch: bool,
    pub allow_public_networks: bool,
    pub language: String,
    pub mods_on: bool,
    pub mods_ack: bool,
    pub onboarded: bool,
    pub advanced_mode: bool,
    pub remote: RemoteSettings,
    pub auto_backup: AutoBackup,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct AntiAfk {
    pub enabled: bool,
    pub interval_min: u32,
}

impl Default for AntiAfk {
    fn default() -> Self {
        Self { enabled: false, interval_min: 15 }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            tab_layout: TabLayout::Top,
            accent: String::new(),
            look: Look::default(),
            corners: 100,
            background_dim: 60,
            background_motion: BackgroundMotion::Focused,
            density: Density::Detailed,
            auto_lock_minutes: 15,
            lock_on_session_lock: true,
            clipboard_clear_seconds: 30,
            cache_minutes: 10,
            multi_instance: true,
            protect_shared_login: true,
            launch_delay_ms: 6_000,
            auto_rejoin: false,
            auto_restart_on_crash: false,
            stay_awake: true,
            stuck_detect: false,
            breaker_max: 3,
            breaker_window_min: 10,
            close_grace_s: 5,
            launch_args: String::new(),
            close_to_tray: false,
            skip_splash: false,
            seasonal: true,
            protect_main: true,
            mute_on_launch: false,
            window_layout: WindowLayout::Off,
            window_titles: WindowTitles::Off,
            borderless_windows: false,
            streamer_mode: false,
            launch_monitor: String::new(),
            keep_spots: false,
            remember_places: false,
            bootstrapper: String::new(),
            client_cpu: 0,
            mem_restart_mb: 0,
            mem_throttle: MemThrottle::default(),
            mem_pressure_close_pct: 0,
            trim_every_min: 0,
            auto_spread: false,
            fair_cap: false,
            load_shield: false,
            tuner: TunerSettings::default(),
            frame_timing: true,
            gpu: Gpu::Auto,
            adaptive: Adaptive::default(),
            bandwidth_kbps: 0,
            anti_afk: AntiAfk::default(),
            discord: DiscordEvents::default(),
            auto_update: false,
            restart_fleet_for_updates: false,
            launcher: Launcher::Aerozine,
            aerozine_turbo: true,
            self_update: true,
            discord_presence: true,
            discord_rpc: DiscordRpc::default(),
            online_count: true,
            restart_every_h: 0,
            close_after_h: 0,
            news: true,
            show_sponsor: true,
            sign_in_watch: true,
            refresh_sessions: false,
            mcp_access: McpAccess::Off,
            rolimons_values: false,
            minimize_on_launch: false,
            panic_hotkey: String::new(),
            toggle_hotkey: String::new(),
            tile_hotkey: String::new(),
            tiny_hotkey: String::new(),
            minimize_hotkey: String::new(),
            restore_hotkey: String::new(),
            next_client_hotkey: String::new(),
            prev_client_hotkey: String::new(),
            clean_logs: false,
            fps_cap: 0,
            low_graphics: true,
            lighter_rendering: true,
            render_flags: RenderFlags::default(),
            custom_flags: BTreeMap::new(),
            custom_flags_scope: FlagScope::Global,
            lock_purchases: true,
            micro_width: 320,
            micro_height: 240,
            tiny_on_launch: false,
            allow_public_networks: true,
            language: String::new(),
            mods_on: true,
            mods_ack: false,
            onboarded: false,
            advanced_mode: false,
            remote: RemoteSettings::default(),
            auto_backup: AutoBackup::default(),
        }
    }
}

impl Settings {
    pub fn relaunches_on(&self) -> bool {
        self.auto_rejoin || self.auto_restart_on_crash || self.mem_restart_mb > 0 || self.restart_every_h > 0
    }
}

#[derive(Deserialize, TS, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsPatch {
    #[ts(optional)]
    pub theme: Option<Theme>,
    #[ts(optional)]
    pub tab_layout: Option<TabLayout>,
    #[ts(optional)]
    pub accent: Option<String>,
    #[ts(optional)]
    pub look: Option<Look>,
    #[ts(optional)]
    pub corners: Option<u8>,
    #[ts(optional)]
    pub background_dim: Option<u8>,
    #[ts(optional)]
    pub background_motion: Option<BackgroundMotion>,
    #[ts(optional)]
    pub density: Option<Density>,
    #[ts(optional)]
    pub auto_lock_minutes: Option<u32>,
    #[ts(optional)]
    pub lock_on_session_lock: Option<bool>,
    #[ts(optional)]
    pub clipboard_clear_seconds: Option<u32>,
    #[ts(optional)]
    pub cache_minutes: Option<u32>,
    #[ts(optional)]
    pub protect_shared_login: Option<bool>,
    #[ts(optional)]
    pub launch_delay_ms: Option<u32>,
    #[ts(optional)]
    pub auto_rejoin: Option<bool>,
    #[ts(optional)]
    pub auto_restart_on_crash: Option<bool>,
    #[ts(optional)]
    pub stay_awake: Option<bool>,
    #[ts(optional)]
    pub stuck_detect: Option<bool>,
    #[ts(optional)]
    pub breaker_max: Option<u32>,
    #[ts(optional)]
    pub breaker_window_min: Option<u32>,
    #[ts(optional)]
    pub close_grace_s: Option<u32>,
    #[ts(optional)]
    pub launch_args: Option<String>,
    #[ts(optional)]
    pub close_to_tray: Option<bool>,
    #[ts(optional)]
    pub skip_splash: Option<bool>,
    #[ts(optional)]
    pub seasonal: Option<bool>,
    #[ts(optional)]
    pub protect_main: Option<bool>,
    #[ts(optional)]
    pub mute_on_launch: Option<bool>,
    #[ts(optional)]
    pub window_layout: Option<WindowLayout>,
    #[ts(optional)]
    pub window_titles: Option<WindowTitles>,
    #[ts(optional)]
    pub borderless_windows: Option<bool>,
    #[ts(optional)]
    pub streamer_mode: Option<bool>,
    #[ts(optional)]
    pub launch_monitor: Option<String>,
    #[ts(optional)]
    pub keep_spots: Option<bool>,
    #[ts(optional)]
    pub remember_places: Option<bool>,
    #[ts(optional)]
    pub bootstrapper: Option<String>,
    #[ts(optional)]
    pub client_cpu: Option<u8>,
    #[ts(optional)]
    pub mem_restart_mb: Option<u32>,
    #[ts(optional)]
    pub mem_throttle: Option<MemThrottle>,
    #[ts(optional)]
    pub mem_pressure_close_pct: Option<u8>,
    #[ts(optional)]
    pub trim_every_min: Option<u32>,
    #[ts(optional)]
    pub auto_spread: Option<bool>,
    #[ts(optional)]
    pub fair_cap: Option<bool>,
    #[ts(optional)]
    pub load_shield: Option<bool>,
    #[ts(optional)]
    pub tuner: Option<TunerSettings>,
    #[ts(optional)]
    pub frame_timing: Option<bool>,
    #[ts(optional)]
    pub gpu: Option<Gpu>,
    #[ts(optional)]
    pub adaptive: Option<Adaptive>,
    #[ts(optional)]
    pub anti_afk: Option<AntiAfk>,
    #[ts(optional)]
    pub discord: Option<DiscordEvents>,
    #[ts(optional)]
    pub auto_update: Option<bool>,
    #[ts(optional)]
    pub restart_fleet_for_updates: Option<bool>,
    #[ts(optional)]
    pub launcher: Option<Launcher>,
    #[ts(optional)]
    pub aerozine_turbo: Option<bool>,
    #[ts(optional)]
    pub self_update: Option<bool>,
    #[ts(optional)]
    pub discord_presence: Option<bool>,
    #[ts(optional)]
    pub discord_rpc: Option<DiscordRpc>,
    #[ts(optional)]
    pub online_count: Option<bool>,
    #[ts(optional)]
    pub restart_every_h: Option<u32>,
    #[ts(optional)]
    pub close_after_h: Option<u32>,
    #[ts(optional)]
    pub news: Option<bool>,
    #[ts(optional)]
    pub show_sponsor: Option<bool>,
    #[ts(optional)]
    pub sign_in_watch: Option<bool>,
    #[ts(optional)]
    pub refresh_sessions: Option<bool>,
    #[ts(optional)]
    pub mcp_access: Option<McpAccess>,
    #[ts(optional)]
    pub rolimons_values: Option<bool>,
    #[ts(optional)]
    pub minimize_on_launch: Option<bool>,
    #[ts(optional)]
    pub panic_hotkey: Option<String>,
    #[ts(optional)]
    pub toggle_hotkey: Option<String>,
    #[ts(optional)]
    pub tile_hotkey: Option<String>,
    #[ts(optional)]
    pub tiny_hotkey: Option<String>,
    #[ts(optional)]
    pub minimize_hotkey: Option<String>,
    #[ts(optional)]
    pub restore_hotkey: Option<String>,
    #[ts(optional)]
    pub next_client_hotkey: Option<String>,
    #[ts(optional)]
    pub prev_client_hotkey: Option<String>,
    #[ts(optional)]
    pub clean_logs: Option<bool>,
    #[ts(optional)]
    pub fps_cap: Option<u32>,
    #[ts(optional)]
    pub low_graphics: Option<bool>,
    #[ts(optional)]
    pub lighter_rendering: Option<bool>,
    #[ts(optional)]
    pub render_flags: Option<RenderFlags>,
    #[ts(optional)]
    pub custom_flags: Option<BTreeMap<String, String>>,
    #[ts(optional)]
    pub custom_flags_scope: Option<FlagScope>,
    #[ts(optional)]
    pub lock_purchases: Option<bool>,
    #[ts(optional)]
    pub micro_width: Option<u32>,
    #[ts(optional)]
    pub micro_height: Option<u32>,
    #[ts(optional)]
    pub tiny_on_launch: Option<bool>,
    #[ts(optional)]
    pub allow_public_networks: Option<bool>,
    #[ts(optional)]
    pub language: Option<String>,
    #[ts(optional)]
    pub mods_on: Option<bool>,
    #[ts(optional)]
    pub mods_ack: Option<bool>,
    #[ts(optional)]
    pub onboarded: Option<bool>,
    #[ts(optional)]
    pub advanced_mode: Option<bool>,
    #[ts(optional)]
    pub remote: Option<RemoteSettings>,
}

use tauri::{AppHandle, Manager, State};

use super::instances::protect_running;
use super::performance::apply_performance;
use super::{blocking, unlocked};
use crate::App;
use crate::error::{AppError, Result};
use crate::model::*;

const BACKGROUND_KEY: &str = "background";
const BACKGROUND_MAX: u64 = 16 * 1024 * 1024;

pub(super) fn is_image(b: &[u8]) -> bool {
    b.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a])
        || b.starts_with(&[0xff, 0xd8, 0xff])
        || b.starts_with(b"GIF8")
        || (b.len() >= 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP")
}

#[tauri::command]
pub async fn background_set(app: AppHandle, path: String) -> Result<()> {
    blocking(move || -> Result<()> {
        if std::fs::metadata(&path)?.len() > BACKGROUND_MAX {
            return Err(AppError::Invalid(tr!("Pick an image of 16 MB or less.")));
        }
        let bytes = std::fs::read(&path)?;
        if !is_image(&bytes) {
            return Err(AppError::Invalid(tr!("Pick a PNG, JPEG, WebP or GIF image.")));
        }
        app.state::<App>().db.set_blob(BACKGROUND_KEY, Some(&bytes))
    })
    .await?
}

#[tauri::command]
pub async fn background_clear(app: AppHandle) -> Result<()> {
    blocking(move || app.state::<App>().db.set_blob(BACKGROUND_KEY, None)).await?
}

#[tauri::command]
pub async fn background_get(app: AppHandle) -> Result<tauri::ipc::Response> {
    let bytes = blocking(move || app.state::<App>().db.blob(BACKGROUND_KEY)).await??;
    Ok(tauri::ipc::Response::new(bytes.unwrap_or_default()))
}

#[tauri::command(async)]
pub fn rpc_preview(s: State<'_, App>) -> Result<crate::model::RpcPreview> {
    crate::rpc::preview(&s)
}

pub fn set_panic_hotkey(app: &AppHandle, old: &str, key: &str) -> Result<()> {
    swap_hotkey(app, old, key, "panic")?;
    *PANIC_KEY.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
        if key.is_empty() { None } else { parse_hotkey(key).ok() };
    Ok(())
}

static PANIC_KEY: std::sync::Mutex<Option<tauri_plugin_global_shortcut::Shortcut>> = std::sync::Mutex::new(None);

pub fn is_panic_key(key: &tauri_plugin_global_shortcut::Shortcut) -> bool {
    PANIC_KEY.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() == Some(key)
}

fn swap_hotkey(app: &AppHandle, old: &str, key: &str, what: &str) -> Result<()> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let parse = parse_hotkey;
    let new = if key.is_empty() { None } else { Some(parse(key)?) };
    let gs = app.global_shortcut();
    let old = parse(old).ok().filter(|&o| gs.is_registered(o));
    if new == old {
        return Ok(());
    }
    if let Some(o) = old
        && let Err(e) = gs.unregister(o)
    {
        log::warn!("could not unregister the old {what} hotkey: {e}");
    }
    if let Some(n) = new
        && let Err(e) = gs.register(n)
    {
        if let Some(o) = old
            && let Err(e) = gs.register(o)
        {
            log::warn!("could not re-register the old {what} hotkey; none is bound: {e}");
        }
        log::warn!("could not register the {what} hotkey {key}: {e}");
        return Err(AppError::Invalid(tr!(
            "Windows wouldn't give RoALT {key}: another app probably uses it. Pick another.",
            key = key
        )));
    }
    Ok(())
}

pub(crate) fn parse_hotkey(k: &str) -> Result<tauri_plugin_global_shortcut::Shortcut> {
    k.parse().map_err(|_| {
        AppError::Invalid(tr!(
            "\"{k}\" isn't a key combination, like Ctrl+Shift+F12.",
            k = k.chars().take(32).collect::<String>()
        ))
    })
}

#[tauri::command]
pub fn discord_get(s: State<'_, App>) -> Result<DiscordStatus> {
    crate::discord::status(&s)
}

#[tauri::command]
pub fn discord_set(s: State<'_, App>, url: Option<String>) -> Result<DiscordStatus> {
    crate::discord::set(&s, url.as_deref())
}

#[tauri::command]
pub async fn discord_test(s: State<'_, App>) -> Result<()> {
    crate::discord::test(&s).await
}

pub(super) fn set_settings_on_main(app: &AppHandle, patch: SettingsPatch) -> Result<Settings> {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || _ = tx.send(set_settings(&handle, &handle.state::<App>(), patch)))
        .map_err(|e| AppError::Internal(e.to_string()))?;
    rx.recv().map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command(async)]
pub fn settings_get(s: State<'_, App>) -> Result<Settings> {
    s.db.settings()
}

const CORNERS: [u8; 5] = [0, 50, 100, 150, 200];
pub(super) const LOOK_MAX: usize = 64;

fn is_colour(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn checked_look(mut l: crate::model::Look) -> Result<crate::model::Look> {
    let id_ok = |k: &str| {
        (1..=24).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    if l.colors.len() > LOOK_MAX || !l.colors.iter().all(|(k, c)| id_ok(k) && is_colour(c)) {
        return Err(AppError::Invalid(tr!("That theme has a colour RoALT can't use.")));
    }
    for c in l.colors.values_mut() {
        c.make_ascii_lowercase();
    }
    Ok(l)
}

#[tauri::command]
pub fn settings_set(app: AppHandle, s: State<'_, App>, patch: SettingsPatch) -> Result<Settings> {
    set_settings(&app, &s, patch)
}

pub(crate) fn set_settings(app: &AppHandle, s: &App, patch: SettingsPatch) -> Result<Settings> {
    if patch.auto_lock_minutes.is_some() || patch.lock_on_session_lock.is_some() {
        unlocked(s)?;
    }
    let change = s.db.settings_change();
    let mut v = s.db.settings()?;
    apply_performance(&mut v, &patch)?;
    if let Some(t) = patch.theme {
        v.theme = t
    }
    if let Some(l) = &patch.language {
        if !(l.is_empty() || crate::i18n::LANGS.contains(&l.as_str())) {
            return Err(AppError::Invalid(tr!("That language isn't available.")));
        }
        v.language = l.clone();
    }
    if let Some(a) = patch.accent {
        if !(a.is_empty() || is_colour(&a)) {
            return Err(AppError::Invalid(tr!("The accent must be a #rrggbb colour.")));
        }
        v.accent = a.to_ascii_lowercase();
    }
    if let Some(l) = patch.look {
        v.look = checked_look(l)?
    }
    if let Some(c) = patch.corners {
        if !CORNERS.contains(&c) {
            return Err(AppError::Invalid(tr!("Corners must be 0, 50, 100, 150 or 200 %.")));
        }
        v.corners = c;
    }
    if let Some(d) = patch.background_dim {
        if d > 95 {
            return Err(AppError::Invalid(tr!("The background dim must be 0 to 95 %.")));
        }
        v.background_dim = d;
    }
    if let Some(m) = patch.background_motion {
        v.background_motion = m
    }
    if let Some(d) = patch.density {
        v.density = d
    }
    if let Some(m) = patch.auto_lock_minutes {
        if m > 24 * 60 {
            return Err(AppError::Invalid(tr!("Auto-lock can be at most 24 hours.")));
        }
        v.auto_lock_minutes = m;
    }
    if let Some(l) = patch.lock_on_session_lock {
        v.lock_on_session_lock = l
    }
    if let Some(c) = patch.clipboard_clear_seconds {
        if !(5..=300).contains(&c) {
            return Err(AppError::Invalid(tr!("Clipboard clearing must be between 5 and 300 seconds.")));
        }
        v.clipboard_clear_seconds = c;
    }
    if let Some(c) = patch.cache_minutes {
        if !(1..=24 * 60).contains(&c) {
            return Err(AppError::Invalid(tr!("Cache time must be between 1 minute and 24 hours.")));
        }
        v.cache_minutes = c;
    }
    if let Some(r) = patch.auto_rejoin {
        v.auto_rejoin = r
    }
    if let Some(r) = patch.auto_restart_on_crash {
        v.auto_restart_on_crash = r
    }
    if let Some(a) = patch.stay_awake {
        v.stay_awake = a
    }
    if let Some(a) = patch.stuck_detect {
        v.stuck_detect = a
    }
    if let Some(n) = patch.breaker_max {
        if !(1..=20).contains(&n) {
            return Err(AppError::Invalid(tr!("The restart limit must be between 1 and 20.")));
        }
        v.breaker_max = n;
    }
    if let Some(m) = patch.breaker_window_min {
        if !(1..=240).contains(&m) {
            return Err(AppError::Invalid(tr!("The restart window must be between 1 minute and 4 hours.")));
        }
        v.breaker_window_min = m;
    }
    if let Some(g) = patch.close_grace_s {
        if !(1..=60).contains(&g) {
            return Err(AppError::Invalid(tr!("The close grace must be between 1 and 60 seconds.")));
        }
        v.close_grace_s = g;
    }
    if let Some(a) = patch.launch_args {
        crate::launcher::launch_args(&a)?;
        v.launch_args = a.trim().to_owned();
    }
    if let Some(f) = patch.custom_flags {
        crate::launcher::flags::check(&f)?;
        v.custom_flags = f;
    }
    if let Some(c) = patch.custom_flags_scope {
        v.custom_flags_scope = c
    }
    if let Some(l) = patch.lock_purchases {
        v.lock_purchases = l
    }
    if let Some(m) = patch.mods_on {
        v.mods_on = m
    }
    if let Some(m) = patch.mods_ack {
        v.mods_ack = m
    }
    if let Some(o) = patch.onboarded {
        v.onboarded = o
    }
    if let Some(a) = patch.advanced_mode {
        v.advanced_mode = a
    }
    if let Some(l) = patch.tab_layout {
        v.tab_layout = l
    }
    if let Some(c) = patch.close_to_tray {
        v.close_to_tray = c
    }
    if let Some(s) = patch.skip_splash {
        v.skip_splash = s
    }
    if let Some(s) = patch.seasonal {
        v.seasonal = s
    }
    if let Some(p) = patch.protect_main {
        v.protect_main = p
    }
    if let Some(m) = patch.mute_on_launch {
        v.mute_on_launch = m
    }
    if let Some(l) = patch.window_layout {
        v.window_layout = l
    }
    if let Some(t) = patch.window_titles {
        v.window_titles = t
    }
    if let Some(b) = patch.borderless_windows {
        v.borderless_windows = b
    }
    if let Some(m) = patch.streamer_mode {
        v.streamer_mode = m
    }
    if let Some(m) = patch.launch_monitor {
        if m.len() > 64 {
            return Err(AppError::Internal("monitor name too long".into()));
        }
        v.launch_monitor = m;
    }
    if let Some(k) = patch.keep_spots {
        v.keep_spots = k
    }
    if let Some(r) = patch.remember_places {
        v.remember_places = r
    }
    if let Some(a) = patch.anti_afk {
        if !(1..=19).contains(&a.interval_min) {
            return Err(AppError::Invalid(tr!("Anti-AFK must press a key every 1 to 19 minutes.")));
        }
        v.anti_afk = a;
    }
    if let Some(mut d) = patch.discord {
        if d.status_every_min != 0 && !(5..=24 * 60).contains(&d.status_every_min) {
            return Err(AppError::Invalid(tr!("The status summary must be off (0) or every 5 minutes to 24 hours.")));
        }
        if !crate::activity::valid_clock(&d.report_at) {
            return Err(AppError::Invalid(tr!("The night report must be off or at a time like 07:00.")));
        }
        d.ping = crate::discord::parse_ping(&d.ping)?;
        v.discord = d;
    }
    if let Some(a) = patch.auto_update {
        v.auto_update = a
    }
    if let Some(a) = patch.restart_fleet_for_updates {
        v.restart_fleet_for_updates = a
    }
    if let Some(l) = patch.launcher {
        v.launcher = l
    }
    if let Some(t) = patch.aerozine_turbo {
        v.aerozine_turbo = t
    }
    let self_update = patch.self_update.filter(|&u| u != v.self_update);
    if let Some(u) = self_update {
        v.self_update = u
    }
    if let Some(p) = patch.discord_presence {
        v.discord_presence = p
    }
    if let Some(mut r) = patch.discord_rpc {
        let line = |t: &str, max: usize| t.trim().chars().take(max).collect::<String>();
        for t in [&mut r.custom_details, &mut r.custom_state, &mut r.idle_details, &mut r.idle_state, &mut r.image_text]
        {
            *t = line(t, 128);
        }
        for t in [&mut r.button1_label, &mut r.button2_label] {
            *t = line(t, 32);
        }
        for u in [&mut r.image_url, &mut r.button1_url, &mut r.button2_url] {
            *u = u.trim().to_owned();
            if !u.is_empty() && !crate::rpc::is_link(u) {
                return Err(AppError::Invalid(tr!("Links must start with https:// and have no spaces.")));
            }
        }
        v.discord_rpc = r;
    }
    if let Some(o) = patch.online_count {
        v.online_count = o
    }
    if let Some(o) = patch.news {
        v.news = o
    }
    if let Some(o) = patch.show_sponsor {
        v.show_sponsor = o
    }
    if let Some(o) = patch.sign_in_watch {
        v.sign_in_watch = o
    }
    if let Some(o) = patch.refresh_sessions {
        v.refresh_sessions = o
    }
    if let Some(o) = patch.mcp_access {
        v.mcp_access = o
    }
    for (hours, to) in [(patch.restart_every_h, &mut v.restart_every_h), (patch.close_after_h, &mut v.close_after_h)] {
        if let Some(h) = hours {
            if h > 7 * 24 {
                return Err(AppError::Invalid(tr!("The timer must be off (0) or 1 to 168 hours.")));
            }
            *to = h;
        }
    }
    if let Some(r) = patch.rolimons_values {
        v.rolimons_values = r
    }
    if let Some(c) = patch.clean_logs {
        v.clean_logs = c
    }
    if let Some(d) = patch.launch_delay_ms {
        if !(2_000..=60_000).contains(&d) {
            return Err(AppError::Invalid(tr!("The launch delay must be between 2 and 60 seconds.")));
        }
        v.launch_delay_ms = d;
    }
    let protect = patch.protect_shared_login.filter(|&p| p != v.protect_shared_login);
    if let Some(p) = protect {
        v.protect_shared_login = p
    }
    let bootstrapper = patch.bootstrapper.filter(|b| *b != v.bootstrapper);
    if let Some(b) = &bootstrapper {
        #[cfg(windows)]
        let known = crate::launcher::bootstrappers::can_choose(b);
        #[cfg(not(windows))]
        let known = false;
        if !b.is_empty() && !known {
            return Err(AppError::Invalid(tr!(
                "RoALT can't start Roblox through that program. Pick one from the list."
            )));
        }
        v.bootstrapper.clone_from(b);
    }
    if let Some(cpu) = patch.client_cpu.filter(|&cpu| cpu != v.client_cpu) {
        if usize::from(cpu) > crate::instances::limits::cpus().len() {
            return Err(AppError::Invalid(tr!("That CPU isn't in this PC. Pick one from the list.")));
        }
        v.client_cpu = cpu;
    }
    let had = v.panic_hotkey.clone();
    if let Some(k) = patch.panic_hotkey.as_deref()
        && parse_hotkey(k.trim()).is_ok_and(|p| crate::hotkeys::id_of(&p).is_some())
    {
        return Err(AppError::Invalid(tr!("{key} is set for two things. Give each its own key.", key = k.trim())));
    }
    if let Some(k) = patch.panic_hotkey {
        set_panic_hotkey(app, &had, k.trim())?;
        v.panic_hotkey = k.trim().to_owned();
    }
    if let Some(a) = patch.allow_public_networks {
        v.allow_public_networks = a
    }
    let remote_changed = patch.remote.is_some();
    if let Some(mut r) = patch.remote {
        r.pc_name = r.pc_name.trim().chars().take(48).collect();
        r.relay_url = crate::remote::validate_relay_url(&r.relay_url)?;
        v.remote = r;
    }
    let keys = [
        (&patch.toggle_hotkey, &mut v.toggle_hotkey),
        (&patch.tile_hotkey, &mut v.tile_hotkey),
        (&patch.tiny_hotkey, &mut v.tiny_hotkey),
        (&patch.minimize_hotkey, &mut v.minimize_hotkey),
        (&patch.restore_hotkey, &mut v.restore_hotkey),
        (&patch.next_client_hotkey, &mut v.next_client_hotkey),
        (&patch.prev_client_hotkey, &mut v.prev_client_hotkey),
    ];
    let (mut rekey, mut changed) = (false, Vec::new());
    for (new, to) in keys {
        if let Some(k) = new {
            if k.trim() != to.as_str() {
                changed.push(k.trim());
            }
            *to = k.trim().to_owned();
            rekey = true;
        }
    }
    if rekey && let Err(e) = crate::hotkeys::try_change(app, Some(&v), None, &changed) {
        if v.panic_hotkey != had
            && let Err(e) = set_panic_hotkey(app, &v.panic_hotkey, &had)
        {
            log::warn!("could not roll back the panic hotkey: {e}");
        }
        return Err(e);
    }
    let rest = s.db.save_settings(&v);
    if rest.is_err() {
        if rekey {
            crate::hotkeys::sync(app);
        }
        if v.panic_hotkey != had
            && let Err(e) = set_panic_hotkey(app, &v.panic_hotkey, &had)
        {
            log::warn!("could not roll back the panic hotkey after a failed save: {e}");
        }
    }
    drop(change);
    rest?;
    match protect {
        Some(false) => s.multi.release_shared(),
        Some(true) if v.multi_instance => protect_running(s, &v),
        _ => {}
    }
    if let Some(on) = patch.keep_spots {
        s.tracker.keep_spots(on, None);
        if !on && let Err(e) = s.db.set_setting_value(crate::instances::SPOTS_KEY, None) {
            log::warn!("could not forget the layout spots: {e}");
        }
    }
    #[cfg(windows)]
    if patch.remember_places == Some(false) {
        crate::instances::places::forget(&s.db);
    }
    #[cfg(windows)]
    if bootstrapper.is_some() {
        crate::launcher::bootstrappers::choose(&v.bootstrapper);
        crate::launcher::update::publish(app);
    }
    crate::browse::set_lock(v.lock_purchases);
    if patch.language.is_some() {
        crate::i18n::set(&v.language);
    }
    crate::tray::refresh(app);
    if let Some(u) = self_update {
        crate::self_update::switched(app, u);
    }
    if remote_changed {
        s.remote.notify_settings_changed();
    }
    Ok(v)
}

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use super::reasons::Policy;
use super::tracker::Rejoin;
use crate::App;
use crate::commands::{self, notice};
use crate::error::AppError;
use crate::launcher::bulk::{jittered, shown_name};
use crate::model::{AccountStatus, AccountSummary, ActivityKind, CrashKind, Instance, InstanceState, LaunchTarget, Settings, Standing};

static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const RECENT_KEY: &str = "rejoin_recent";
const RECENT_KEEP_MS: i64 = 24 * 60 * 60 * 1000;

struct RecentStore {
    loaded: bool,
    entries: Vec<(i64, VecDeque<i64>)>,
}

static RECENT: Mutex<RecentStore> = Mutex::new(RecentStore { loaded: false, entries: Vec::new() });

const RETRY_FOR: Duration = Duration::from_secs(60 * 60);
static WOKE: Mutex<Option<Instant>> = Mutex::new(None);
static ASLEEP: AtomicBool = AtomicBool::new(false);
const OUTAGE_MAX: Duration = Duration::from_secs(12 * 60 * 60);
const WAVE_K: usize = 3;
const WAVE_WINDOW: Duration = Duration::from_secs(30);
const AWAY_MS: u32 = 10 * 60 * 1000;

struct Outage {
    drops: VecDeque<(Instant, i64)>,
    since: Option<(i64, Instant)>,
}

static OUTAGE: Mutex<Outage> = Mutex::new(Outage { drops: VecDeque::new(), since: None });
static RETRY_NOW: tokio::sync::Notify = tokio::sync::Notify::const_new();
static CHECK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static WAITING_SAID: Mutex<Option<Instant>> = Mutex::new(None);
const WAITING_SAY_EVERY: Duration = Duration::from_secs(5 * 60);
static CRASH_HINT_SAID: AtomicBool = AtomicBool::new(false);
static UNLOCKED: Mutex<Vec<(i64, i64)>> = Mutex::new(Vec::new());

pub fn handle(app: &AppHandle, rejoins: Vec<Rejoin>) {
    if rejoins.is_empty() {
        return;
    }
    let s = app.state::<App>();
    let v = match s.db.settings() {
        Ok(v) => v,
        Err(e) => {
            log::error!("auto-rejoin/restart: could not read settings, {} pending dropped: {e}", rejoins.len());
            return;
        }
    };
    let (on, off): (Vec<Rejoin>, Vec<Rejoin>) = rejoins.into_iter().partition(|r| wanted(&s, &v, r));
    if v.auto_rejoin
        && off.iter().any(|r| r.cause == CrashKind::Crash && s.db.effective(r.account_id).is_ok_and(|a| !a.allow_disconnect))
        && !CRASH_HINT_SAID.swap(true, Ordering::Relaxed)
    {
        notice(app, true, tr!("A client closed unexpectedly and wasn't relaunched: {rejoin} only covers disconnects. To relaunch crashed clients too, turn on {restart} in Settings.", rejoin = tr!("Auto-rejoin"), restart = tr!("Auto-restart after a crash")));
    }
    let mut dropped = Vec::new();
    for r in on {
        let account = s
            .db
            .effective(r.account_id)
            .inspect_err(|e| {
                if !matches!(e, crate::error::AppError::NotFound) {
                    log::warn!("auto-rejoin: could not read account {}: {e}", r.account_id);
                }
            })
            .ok();
        if account.as_ref().is_some_and(|a| a.allow_disconnect) {
            continue;
        }
        if r.outage {
            dropped.push(r.account_id);
        }
        if r.policy == Policy::Never {
            let Some(advice) = s.tracker.get(&r.from).and_then(|i| i.advice) else { continue };
            let note = tr!("Not rejoined: {what}", what = advice.what);
            s.tracker.give_up(&r.from, note.clone());
            record_gave_up(app, account.as_ref(), r.account_id, note);
            commands::instances_changed(app);
            continue;
        }
        if !s.tracker.begin_relaunch(&r.from, commands::now_ms()) {
            continue;
        }
        let user_id = account.map(|a| a.user_id);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let from = r.from.clone();
            rejoin(&app, r, user_id).await;
            app.state::<App>().tracker.end_relaunch(&from);
            commands::instances_changed(&app);
        });
    }
    if !dropped.is_empty() {
        note_drops(app, &dropped);
    }
}

fn outage() -> std::sync::MutexGuard<'static, Outage> {
    OUTAGE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn outage_since() -> Option<i64> {
    outage().since.map(|(ms, _)| ms)
}

fn note_drops(app: &AppHandle, accounts: &[i64]) {
    let now = Instant::now();
    let clients = {
        let mut o = outage();
        o.drops.extend(accounts.iter().map(|&a| (now, a)));
        let n = wave(&mut o.drops, now);
        if o.since.is_some() || n < WAVE_K {
            return;
        }
        o.since = Some((commands::now_ms(), now));
        n
    };
    log::warn!("outage: {clients} accounts dropped within {} s; relaunches wait up to {} h", WAVE_WINDOW.as_secs(), OUTAGE_MAX.as_secs() / 3600);
    notice(app, true, tr!("Roblox or the connection seems to be down (clients dropped at once: {n}). RoALT waits and brings them back.", n = clients));
    crate::activity::record(app, None, None, ActivityKind::Outage, Some(&clients.to_string()));
    crate::discord::notify(app, crate::discord::Event::Outage { clients });
    commands::instances_changed(app);
}

fn wave(drops: &mut VecDeque<(Instant, i64)>, now: Instant) -> usize {
    drops.retain(|(t, _)| now.saturating_duration_since(*t) <= WAVE_WINDOW);
    let mut ids: Vec<i64> = drops.iter().map(|(_, a)| *a).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.len()
}

pub fn got_through(app: &AppHandle) {
    let Some((since_ms, started)) = ({
        let mut o = outage();
        o.since.take().inspect(|_| o.drops.clear())
    }) else {
        return;
    };
    let minutes = started.elapsed().as_secs() / 60;
    log::info!("outage over after {minutes} min");
    forget_since(&app.state::<App>().db, since_ms);
    let back = tr!("Back after {minutes} min: clients are coming back.", minutes = minutes);
    notice(app, false, back);
    crate::activity::record(app, None, None, ActivityKind::Recovered, Some(&format!("{minutes} min")));
    crate::discord::notify(app, crate::discord::Event::Recovered { minutes });
    retry_now();
    commands::instances_changed(app);
}

pub fn end_outage_if_idle(app: &AppHandle) {
    if outage_since().is_none() || app.state::<App>().tracker.any_returning() {
        return;
    }
    outage().since = None;
    log::info!("outage: nothing waits any more");
    commands::instances_changed(app);
}

fn forget_since(db: &crate::storage::Db, since_ms: i64) {
    let window_ms = db.settings().map_or(0, |v| i64::from(v.breaker_window_min) * 60_000);
    let encoded = {
        let mut store = RECENT.lock().unwrap_or_else(|e| e.into_inner());
        if !store.loaded {
            return;
        }
        drop_since(&mut store.entries, since_ms);
        encode_recent(&store.entries, commands::now_ms(), window_ms.max(RECENT_KEEP_MS))
    };
    if let Err(e) = db.set_setting_value(RECENT_KEY, Some(&encoded)) {
        log::debug!("auto-rejoin: could not persist breaker history: {e}");
    }
}

fn drop_since(entries: &mut [(i64, VecDeque<i64>)], since_ms: i64) {
    for (_, times) in entries.iter_mut() {
        times.retain(|&t| t < since_ms);
    }
}

pub fn retry_now() {
    RETRY_NOW.notify_waiters();
}

pub fn woke() {
    *WOKE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    ASLEEP.store(false, Ordering::Relaxed);
    retry_now();
}

// A task can thaw before Windows' resume message arrives.
pub fn sleeping() {
    ASLEEP.store(true, Ordering::Relaxed);
}

fn woke_at() -> Option<Instant> {
    *WOKE.lock().unwrap_or_else(|e| e.into_inner())
}

fn wanted(s: &App, v: &Settings, r: &Rejoin) -> bool {
    let own = s.db.account(r.account_id).ok().and_then(|a| a.profile);
    let rule = s.tracker.get(&r.from).and_then(|i| s.db.game_rule_for(&i));
    enabled(&crate::performance::layered(v, rule.as_ref(), own.as_ref()), r.cause)
}

fn enabled(v: &Settings, cause: CrashKind) -> bool {
    match cause {
        CrashKind::Disconnect => v.auto_rejoin,
        CrashKind::Crash | CrashKind::Hang => v.auto_restart_on_crash,
        CrashKind::Mem => v.mem_restart_mb > 0,
        CrashKind::Timed => v.restart_every_h > 0,
    }
}

async fn rejoin(app: &AppHandle, r: Rejoin, user_id: Option<i64>) {
    let s = app.state::<App>();
    let v = s.db.settings().unwrap_or_else(|e| {
        log::warn!("auto-rejoin of instance {}: could not read settings, using defaults: {e}", r.from);
        Settings::default()
    });
    let window_ms = i64::from(v.breaker_window_min) * 60_000;
    let now = commands::now_ms();
    let n = with_recent(&s.db, r.account_id, |t| recent_ms(t, now, window_ms)) + u32::from(cooling(&unlocked_list(), r.account_id, now));
    let (kills, started) = (s.bulk.kills(), Instant::now());
    let mut since = started;
    let (mut closed, mut tries) = (false, 0);
    let mut wait = first_wait(r.policy, jittered(backoff(v.launch_delay_ms, n)));
    let mut press = RETRY_NOW.notified();
    let mut parked = false;
    loop {
        s.tracker.set_relaunch_at(&r.from, Some(commands::now_ms() + wait.as_millis() as i64));
        let _ = tokio::time::timeout(wait, press).await;
        s.tracker.set_relaunch_at(&r.from, None);
        press = RETRY_NOW.notified();
        let outage = outage_since().is_some();
        parked |= outage;
        if outage {
            since = Instant::now();
        }
        let Some(why) = attempt(app, &s, &r, user_id, kills, &mut closed, parked).await else { return };
        s.tracker.set_relaunch_problem(&r.from, Some(why.clone()));
        commands::instances_changed(app);
        let again = if r.cause == CrashKind::Disconnect { "rejoin" } else { "restart" };
        log::info!("auto-{again} of instance {} waits (try {}): {why}", r.from, tries + 1);
        let awake_since = |t: Instant| woke_at().map_or(t, |w| t.max(w)).elapsed();
        let (total, waited) = (awake_since(started), awake_since(since));
        if !ASLEEP.load(Ordering::Relaxed) && gives_up(total, waited) {
            let minutes = if total >= OUTAGE_MAX { OUTAGE_MAX } else { RETRY_FOR }.as_secs() / 60;
            give_up(&s, &r, closed, tr!("Gave up after {minutes} minutes of trying", minutes = minutes));
            commands::instances_changed(app);
            let acct = s.db.effective(r.account_id).ok();
            let streamer = s.db.settings().is_ok_and(|v| v.streamer_mode);
            let name = acct.as_ref().map_or_else(|| tr!("An account"), |a| shown_name(a, streamer));
            let text = if r.cause == CrashKind::Disconnect {
                tr!("{name} wasn't rejoined after {minutes} minutes of trying: {why}", name = name, minutes = minutes, why = why)
            } else {
                tr!("{name} wasn't restarted after {minutes} minutes of trying: {why}", name = name, minutes = minutes, why = why)
            };
            notice(app, true, text);
            record_gave_up(app, acct.as_ref(), r.account_id, tr!("gave up after {minutes} minutes: {why}", minutes = minutes, why = why));
            return;
        }
        if !outage && say_waiting(Instant::now()) {
            notice(app, false, tr!("Waiting to relaunch clients. RoALT keeps trying for up to {minutes} minutes. Last problem: {why}", minutes = RETRY_FOR.as_secs() / 60, why = why));
        }
        wait = if outage { outage_wait(tries) } else { retry_wait(tries) };
        tries += 1;
    }
}

fn give_up(s: &App, r: &Rejoin, closed: bool, note: String) {
    if closed {
        s.tracker.clear_closing(&r.from);
    }
    s.tracker.give_up(&r.from, note);
}

async fn attempt(app: &AppHandle, s: &App, r: &Rejoin, user_id: Option<i64>, kills: u64, closed: &mut bool, parked: bool) -> Option<String> {
    let v = s.db.settings().unwrap_or_else(|e| {
        log::warn!("auto-rejoin of instance {}: could not read settings, using defaults: {e}", r.from);
        Settings::default()
    });
    let window_ms = i64::from(v.breaker_window_min) * 60_000;
    let over = |closed: bool| s.bulk.kills() != kills || !s.tracker.relaunch_wanted(&r.from, closed);
    if over(*closed) {
        return None;
    }
    let r = &Rejoin { cause: if *closed { r.cause } else { s.tracker.cause_of(&r.from).unwrap_or(r.cause) }, ..r.clone() };
    let account = s
        .db
        .effective(r.account_id)
        .inspect_err(|e| {
            if !matches!(e, crate::error::AppError::NotFound) {
                log::warn!("auto-rejoin: could not read account {}: {e}", r.account_id);
            }
        })
        .ok()
        .filter(|a| Some(a.user_id) == user_id);
    let streamer = s.db.settings().is_ok_and(|v| v.streamer_mode);
    let name = account.as_ref().map_or_else(|| tr!("An account"), |a| shown_name(a, streamer));
    let rejoin = r.cause == CrashKind::Disconnect;
    let again = if rejoin { "rejoins" } else { "restarts" };
    if let Some(why) = crate::network::blocked(s) {
        return Some(why);
    }
    let target = effective_target(r, account.as_ref().is_some_and(|a| a.rejoin_same_server));
    if let LaunchTarget::Server { job_id, .. } = &target
        && r.last_server.as_ref() == Some(&target)
    {
        log::info!("auto-rejoin of {}: same server {job_id}", r.from);
    }
    if let LaunchTarget::Server { job_id, .. } = &target
        && r.rescue.as_ref() == Some(&target)
    {
        log::info!("instance {}: teleport failed, rejoining to sibling server {job_id}", r.from);
    }
    let open = |s: &App| s.tracker.get(&r.from).is_some_and(|i| i.state != InstanceState::Exited);
    if open(s) && account.is_some() {
        let _one = CHECK.lock().await;
        if over(*closed) {
            return None;
        }
        let hold = crate::launcher::update::update_hold(s, s.tracker.relaunches_open()).await;
        if over(*closed) {
            return None;
        }
        if let Some(hold) = hold {
            return Some(fleet_or_hold(app, s, hold));
        }
        crate::launcher::update::publish(app);
        let check = crate::launcher::launch_check(s, r.account_id, &target).await;
        if over(*closed) {
            return None;
        }
        if let Err(e) = check {
            if let Err(e) = commands::record_cookie_error(app, s, r.account_id, &e) {
                log::warn!("auto-{again}: could not record account {}'s cookie problem: {e}", r.account_id);
            }
            return failed(app, account.as_ref(), r.account_id, &name, rejoin, &e);
        }
    }
    let _turn = TURN.lock().await;
    let wait_until = Instant::now() + crate::launcher::update::INSTALL_TIMEOUT;
    let busy = loop {
        let busy = s.bulk.begin_rejoin();
        if busy.is_none() || !s.update.installing() || s.bulk.kills() != kills || Instant::now() > wait_until {
            break busy;
        }
        drop(busy);
        tokio::time::sleep(Duration::from_secs(1)).await;
    };
    if over(*closed) {
        return None;
    }
    if s.update.installing() {
        return Some(commands::installing());
    }
    if let Some((why, passes, notify_discord)) = skip_reason(s, r, account.as_ref(), busy.is_none()) {
        if passes {
            return Some(format!("{why}."));
        }
        log::info!("auto-{again} of instance {} skipped: {why}", r.from);
        let text = if rejoin {
            tr!("{name} wasn't rejoined: {why}.", name = name, why = why)
        } else {
            tr!("{name} wasn't restarted: {why}.", name = name, why = why)
        };
        notice(app, false, text);
        if notify_discord {
            record_gave_up(app, account.as_ref(), r.account_id, why);
        }
        return None;
    }
    let n = with_recent(&s.db, r.account_id, |t| recent_ms(t, commands::now_ms(), window_ms));
    if n >= v.breaker_max && outage_since().is_none() {
        log::info!("instance {}: crash breaker tripped ({n} relaunches in {} min)", r.from, v.breaker_window_min);
        let (note, text) = if rejoin {
            (
                trn!(n, "Gave up after {n} rejoin", "Gave up after {n} rejoins"),
                trn!(
                    n,
                    "{name} wasn't rejoined: it needed {n} rejoin in {minutes} minutes, so RoALT gave up.",
                    "{name} wasn't rejoined: it needed {n} rejoins in {minutes} minutes, so RoALT gave up.",
                    name = name,
                    minutes = v.breaker_window_min
                ),
            )
        } else {
            (
                trn!(n, "Gave up after {n} restart", "Gave up after {n} restarts"),
                trn!(
                    n,
                    "{name} wasn't restarted: it needed {n} restart in {minutes} minutes, so RoALT gave up.",
                    "{name} wasn't restarted: it needed {n} restarts in {minutes} minutes, so RoALT gave up.",
                    name = name,
                    minutes = v.breaker_window_min
                ),
            )
        };
        give_up(s, r, *closed, note);
        commands::instances_changed(app);
        notice(app, true, text);
        crate::activity::record(app, Some(r.account_id), Some(&r.from), ActivityKind::Breaker, Some(&format!("{n}/{} min", v.breaker_window_min)));
        if !account.as_ref().is_some_and(|a| a.discord_muted) {
            let name = crate::discord::name_of(account.as_ref(), r.account_id);
            crate::discord::notify(app, crate::discord::Event::Breaker { name, count: n, window_min: v.breaker_window_min });
        }
        return None;
    }
    *closed |= open(s);
    if let Some((pid, started)) = s.tracker.mark_restart(&r.from, Some(r.cause)) {
        let grace = Duration::from_secs(u64::from(v.close_grace_s));
        let ended =
            tauri::async_runtime::spawn_blocking(move || crate::instances::process::close(pid, started, false, grace)).await;
        if let Ok(Err(e)) | Err(e) = ended.map_err(|e| crate::error::AppError::Internal(e.to_string())) {
            log::warn!("auto-{again}: closing instance {} failed: {e}", r.from);
            s.tracker.clear_closing(&r.from);
            *closed = false;
            let text = if rejoin {
                tr!("{name} couldn't be rejoined: its old client didn't close.", name = name)
            } else {
                tr!("{name} couldn't be restarted: its old client didn't close.", name = name)
            };
            notice(app, true, text);
            record_gave_up(app, account.as_ref(), r.account_id, tr!("its old client didn't close"));
            return None;
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while s.tracker.get(&r.from).is_some_and(|i| i.state != InstanceState::Exited) && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        if s.tracker.get(&r.from).is_some_and(|i| i.state != InstanceState::Exited) {
            log::debug!("auto-{again}: instance {} still not exited after 5 s; launching anyway", r.from);
        }
    }
    if over(*closed) {
        log::debug!("auto-{again} of instance {} dropped: Kill all or Close all was pressed", r.from);
        return None;
    }
    let fps_cap = s.tracker.get(&r.from).and_then(|i| i.fps_cap);
    match commands::launch_tracked(app, s, r.account_id, target, None, fps_cap, !*closed, None).await {
        Ok((_, inst)) if !s.tracker.is_relaunching(&r.from) => {
            log::debug!("auto-{again} of instance {} dropped during the launch: closing {}", r.from, inst.id);
            if let Some((pid, started)) = s.tracker.mark_closing(&inst.id) {
                match tauri::async_runtime::spawn_blocking(move || crate::instances::process::close(pid, started, true, Duration::ZERO)).await {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => log::warn!("could not close client {pid} started during close all: {e}"),
                    Err(e) => log::warn!("close of client {pid} started during close all failed: {e}"),
                }
            }
            None
        }
        Ok((_, inst)) => {
            record_relaunch(&s.db, r.account_id, commands::now_ms(), window_ms);
            s.tracker.set_rejoins(&inst.id, r.rejoins, &r.target);
            s.tracker.carry_session(&inst.id, &r.from);
            commands::instances_changed(app);
            log::info!("auto-{again} ({}/{} in the window): instance {} relaunched as {}", n + 1, v.breaker_max, r.from, inst.id);
            crate::activity::record(app, Some(r.account_id), Some(&inst.id), ActivityKind::Restart, Some(r.cause.as_str()));
            if !parked && !account.as_ref().is_some_and(|a| a.discord_muted) {
                let name = crate::discord::name_of(account.as_ref(), r.account_id);
                crate::discord::notify(app, crate::discord::Event::Restart { name, cause: r.cause });
            }
            None
        }
        Err(_) if s.bulk.kills() != kills => None,
        Err(e) => {
            log::warn!("auto-{again} of instance {} failed: {e}", r.from);
            failed(app, account.as_ref(), r.account_id, &name, rejoin, &e)
        }
    }
}

fn fleet_or_hold(app: &AppHandle, s: &App, hold: String) -> String {
    if !s.db.settings().is_ok_and(|v| v.restart_fleet_for_updates) {
        return hold;
    }
    let c = crate::launcher::update::client(s);
    let list = s.tracker.list();
    let loading = list.iter().filter(|i| matches!(i.state, InstanceState::Starting | InstanceState::Joining)).count();
    let tracked_live = list.iter().filter(|i| i.state != InstanceState::Exited).count();
    let roblox_running = super::process::roblox_processes().len().saturating_sub(super::process::idle_tray_copies().len());
    let held = list.iter().any(|i| i.held && i.state != InstanceState::Exited);
    let busy = held || s.bulk.any_busy() || s.update.installing() || s.self_update.installing() || s.update.restarting_fleet();
    let tried = s.update.fleet_tried(c.latest.as_deref());
    let gate = |away| crate::launcher::update::may_restart_fleet(true, &c, tracked_live, roblox_running, loading, away, busy, tried);
    if gate(crate::session::locked() || super::afk::user_idle_ms() >= AWAY_MS) {
        tauri::async_runtime::spawn(crate::launcher::update::restart_fleet(app.clone()));
        tr!("Roblox has an update: restarting every client for it.")
    } else if gate(true) {
        tr!("Roblox has an update. Once nobody has used this PC for 10 minutes, RoALT closes every client, updates Roblox and starts them again.")
    } else {
        hold
    }
}

fn effective_target(r: &Rejoin, same_server: bool) -> LaunchTarget {
    if let Some(rescue) = &r.rescue {
        return rescue.clone();
    }
    if same_server && r.cause == CrashKind::Disconnect && let Some(server) = &r.last_server {
        return server.clone();
    }
    if r.fallback_place && let LaunchTarget::Server { place_id, .. } = &r.target {
        return LaunchTarget::Place { place_id: *place_id, launch_data: None };
    }
    r.target.clone()
}

fn record_gave_up(app: &AppHandle, account: Option<&AccountSummary>, account_id: i64, reason: String) {
    crate::activity::record(app, Some(account_id), None, ActivityKind::GaveUp, Some(&reason));
    if !account.is_some_and(|a| a.discord_muted) {
        let name = crate::discord::name_of(account, account_id);
        crate::discord::notify(app, crate::discord::Event::GaveUp { name, reason });
    }
}

// Roblox missing counts as passing: its updater swaps the install, and that closes clients too.
fn failed(app: &AppHandle, account: Option<&AccountSummary>, account_id: i64, name: &str, rejoin: bool, e: &AppError) -> Option<String> {
    let why = e.message();
    if e.temporary() || crate::launcher::client::find().is_err() {
        return Some(why);
    }
    let text = if rejoin {
        tr!("{name} couldn't be rejoined: {why}", name = name, why = why)
    } else {
        tr!("{name} couldn't be restarted: {why}", name = name, why = why)
    };
    notice(app, true, text);
    record_gave_up(app, account, account_id, why);
    None
}

const BACK_OFF: Duration = Duration::from_secs(90);

fn first_wait(policy: Policy, base: Duration) -> Duration {
    if policy == Policy::BackOff { base.max(BACK_OFF) } else { base }
}

fn retry_wait(tries: u32) -> Duration {
    Duration::from_secs(15 << tries.min(3))
}

fn outage_wait(tries: u32) -> Duration {
    Duration::from_secs([60, 120, 300, 600][tries.min(3) as usize])
}

fn gives_up(total: Duration, since_outage: Duration) -> bool {
    total >= OUTAGE_MAX || since_outage >= RETRY_FOR
}

fn say_waiting(now: Instant) -> bool {
    let mut said = WAITING_SAID.lock().unwrap_or_else(|e| e.into_inner());
    if said.is_some_and(|t| now.saturating_duration_since(t) < WAITING_SAY_EVERY) {
        return false;
    }
    *said = Some(now);
    true
}

fn with_recent<T>(db: &crate::storage::Db, account_id: i64, f: impl FnOnce(&mut VecDeque<i64>) -> T) -> T {
    let mut store = RECENT.lock().unwrap_or_else(|e| e.into_inner());
    if !store.loaded {
        store.loaded = true;
        if let Ok(Some(raw)) = db.setting_value(RECENT_KEY) {
            store.entries = decode_recent(&raw);
        }
    }
    let i = match store.entries.iter().position(|(a, _)| *a == account_id) {
        Some(i) => i,
        None => {
            store.entries.push((account_id, VecDeque::new()));
            store.entries.len() - 1
        }
    };
    f(&mut store.entries[i].1)
}

fn record_relaunch(db: &crate::storage::Db, account_id: i64, now_ms: i64, window_ms: i64) {
    let encoded = {
        let mut store = RECENT.lock().unwrap_or_else(|e| e.into_inner());
        if !store.loaded {
            store.loaded = true;
            if let Ok(Some(raw)) = db.setting_value(RECENT_KEY) {
                store.entries = decode_recent(&raw);
            }
        }
        match store.entries.iter().position(|(a, _)| *a == account_id) {
            Some(i) => store.entries[i].1.push_back(now_ms),
            None => store.entries.push((account_id, VecDeque::from([now_ms]))),
        }
        encode_recent(&store.entries, now_ms, window_ms.max(RECENT_KEEP_MS))
    };
    if let Err(e) = db.set_setting_value(RECENT_KEY, Some(&encoded)) {
        log::debug!("auto-rejoin: could not persist breaker history: {e}");
    }
}

fn recent_ms(times: &mut VecDeque<i64>, now_ms: i64, window_ms: i64) -> u32 {
    while times.front().is_some_and(|&t| now_ms.saturating_sub(t) >= window_ms) {
        times.pop_front();
    }
    times.len() as u32
}

fn encode_recent(entries: &[(i64, VecDeque<i64>)], now_ms: i64, max_age_ms: i64) -> String {
    let pruned: Vec<(i64, Vec<i64>)> = entries
        .iter()
        .filter_map(|(id, q)| {
            let kept: Vec<i64> = q.iter().copied().filter(|&t| now_ms.saturating_sub(t) < max_age_ms).collect();
            (!kept.is_empty()).then_some((*id, kept))
        })
        .collect();
    serde_json::to_string(&pruned).unwrap_or_else(|_| "[]".into())
}

fn decode_recent(raw: &str) -> Vec<(i64, VecDeque<i64>)> {
    serde_json::from_str::<Vec<(i64, Vec<i64>)>>(raw)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(id, v)| (id, VecDeque::from(v)))
        .collect()
}

fn unlocked_list() -> std::sync::MutexGuard<'static, Vec<(i64, i64)>> {
    UNLOCKED.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn unlocked(account_id: i64) {
    let now = commands::now_ms();
    let mut list = unlocked_list();
    list.retain(|&(id, at)| id != account_id && now - at < RECENT_KEEP_MS);
    list.push((account_id, now));
    log::info!("account {account_id} unlocked: auto-rejoin waits longer for it for 24 h");
}

pub fn cooling_last(account_ids: &mut [i64]) {
    let (unlocked, now) = (unlocked_list(), commands::now_ms());
    account_ids.sort_by_key(|&id| cooling(&unlocked, id, now));
}

fn cooling(unlocked: &[(i64, i64)], account_id: i64, now: i64) -> bool {
    unlocked.iter().any(|&(id, at)| id == account_id && now - at < RECENT_KEEP_MS)
}

pub(crate) fn backoff(delay_ms: u32, recent: u32) -> u32 {
    delay_ms.saturating_mul(1 << recent.min(16))
}

fn skip_reason(s: &App, r: &Rejoin, account: Option<&AccountSummary>, batch: bool) -> Option<(String, bool, bool)> {
    let busy = |i: &Instance| {
        i.id != r.from
            && i.account_id == r.account_id
            && matches!(i.state, InstanceState::Starting | InstanceState::Joining | InstanceState::InGame)
    };
    let others = |i: &Instance| i.id != r.from && i.state != InstanceState::Exited;
    if !s.db.settings().inspect_err(|e| log::warn!("auto-rejoin of instance {}: could not read settings: {e}", r.from)).is_ok_and(|v| wanted(s, &v, r)) {
        Some((
            match r.cause {
                CrashKind::Disconnect => tr!("auto-rejoin was turned off"),
                CrashKind::Mem => tr!("the memory restart was turned off"),
                _ => tr!("auto-restart was turned off"),
            },
            false,
            false,
        ))
    } else if s.vault.is_locked() {
        Some((tr!("the vault is locked"), true, false))
    } else if batch {
        Some((tr!("a batch is running"), true, false))
    } else if account.is_none() {
        Some((tr!("it was removed"), false, false))
    } else if account.is_some_and(|a| a.allow_disconnect) {
        Some((tr!("it is set to allow disconnects"), false, false))
    } else if account.is_some_and(|a| a.standing == Standing::Banned) {
        Some((tr!("Roblox banned it"), false, false))
    } else if account.is_some_and(|a| a.status == AccountStatus::Challenged) {
        Some((super::unlock_hint(), false, true))
    } else if account.is_some_and(|a| a.status != AccountStatus::Valid) {
        Some((tr!("its cookie isn't valid. Sign in to it again"), false, true))
    } else if s.tracker.list().iter().any(busy) {
        Some((tr!("it already has a client running"), false, false))
    } else if !s.multi.is_active() && s.tracker.list().iter().any(others) {
        // Without the multi-instance lock the new client would replace the running one.
        Some((tr!("another client is running and multi-instance is off"), false, true))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_back_off_waits_at_least_90_seconds() {
        let base = Duration::from_secs(12);
        assert_eq!(first_wait(Policy::BackOff, base), BACK_OFF);
        assert_eq!(first_wait(Policy::BackOff, Duration::from_secs(120)), Duration::from_secs(120));
        assert_eq!(first_wait(Policy::Rejoin, base), base);
        assert_eq!(first_wait(Policy::ToPlace, base), base);
    }

    #[test]
    fn the_breaker_counts_relaunches_within_the_window() {
        let t0: i64 = 1_700_000_000_000;
        let min: i64 = 60_000;
        let window = 10 * min;
        let mut times = VecDeque::new();
        assert_eq!(recent_ms(&mut times, t0, window), 0);
        for m in [0, 4, 8] {
            times.push_back(t0 + m * min);
        }
        assert_eq!(recent_ms(&mut times, t0 + 9 * min, window), 3, "3 in 10 minutes: a breaker of 3 trips");
        assert_eq!(recent_ms(&mut times, t0 + 10 * min, window), 2);
        assert_eq!(recent_ms(&mut times, t0 + 14 * min, window), 1);
        assert_eq!(times.front(), Some(&(t0 + 8 * min)));
        assert_eq!(recent_ms(&mut times, t0 + 60 * min, window), 0);
        assert!(times.is_empty());
    }

    #[test]
    fn persisted_breaker_round_trips_and_prunes_old_entries() {
        let now: i64 = 1_700_000_000_000;
        let entries = vec![
            (1, VecDeque::from([now - 20_000, now - 5_000])),
            (2, VecDeque::from([now - 100_000])),
        ];
        let json = encode_recent(&entries, now, 30_000);
        let decoded = decode_recent(&json);
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].0, 1);
        assert_eq!(decoded[0].1, VecDeque::from([now - 20_000, now - 5_000]));
        assert!(decode_recent("not valid json").is_empty());
    }

    #[test]
    fn retries_slow_down_to_two_minutes() {
        let secs: Vec<u64> = [0, 1, 2, 3, 4, 40].map(|t| retry_wait(t).as_secs()).to_vec();
        assert_eq!(secs, [15, 30, 60, 120, 120, 120]);
        assert!(RETRY_FOR > 10 * retry_wait(3));
    }

    #[test]
    fn an_outage_slows_retries_and_lifts_the_hour_limit() {
        let secs: Vec<u64> = [0, 1, 2, 3, 4].map(|t| outage_wait(t).as_secs()).to_vec();
        assert_eq!(secs, [60, 120, 300, 600, 600]);
        let min = |m: u64| Duration::from_secs(m * 60);
        assert!(gives_up(min(61), min(61)));
        assert!(!gives_up(min(120), min(1)));
        assert!(!gives_up(min(180), min(59)));
        assert!(gives_up(min(180), min(61)));
        assert!(gives_up(OUTAGE_MAX, Duration::ZERO));
    }

    #[test]
    fn a_wave_needs_three_accounts_within_30_seconds() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut one: VecDeque<(Instant, i64)> = [(at(0), 1), (at(1), 1), (at(2), 1)].into();
        assert_eq!(wave(&mut one, at(2)), 1);
        let mut three: VecDeque<(Instant, i64)> = [(at(0), 1), (at(15), 2), (at(30), 3)].into();
        assert_eq!(wave(&mut three, at(30)), WAVE_K);
        let mut spread: VecDeque<(Instant, i64)> = [(at(0), 1), (at(15), 2), (at(31), 3)].into();
        assert_eq!(wave(&mut spread, at(31)), 2);
        assert_eq!(spread.len(), 2, "the old drop is forgotten");
    }

    #[test]
    fn an_outage_forgets_only_its_own_relaunches() {
        let mut entries = vec![(1, VecDeque::from([100, 200, 300])), (2, VecDeque::from([50]))];
        drop_since(&mut entries, 200);
        assert_eq!(entries, vec![(1, VecDeque::from([100])), (2, VecDeque::from([50]))]);
    }

    #[test]
    fn says_it_is_waiting_once_per_outage_not_once_per_client() {
        let t0 = Instant::now();
        assert!(say_waiting(t0));
        assert!(!say_waiting(t0 + Duration::from_secs(1)));
        assert!(!say_waiting(t0 + WAITING_SAY_EVERY - Duration::from_secs(1)));
        assert!(say_waiting(t0 + WAITING_SAY_EVERY));
    }

    #[test]
    fn only_what_can_pass_by_itself_is_tried_again() {
        let passing = [AppError::Network("x".into()), AppError::RateLimited(5), AppError::Roblox("HTTP 503".into()), AppError::Roblox("no ticket".into()), AppError::Locked, AppError::Wait("x".into()), AppError::Busy("x".into())];
        for e in passing {
            assert!(e.temporary(), "{e}");
        }
        for e in [AppError::CookieInvalid, AppError::Challenge, AppError::BoundSessionRequired, AppError::NotFound, AppError::Invalid("x".into()), AppError::Roblox("HTTP 403".into())] {
            assert!(!e.temporary(), "{e}");
        }
    }

    #[test]
    fn an_unlocked_account_cools_down_for_a_day() {
        let list = [(7, 1_000), (8, 0)];
        assert!(cooling(&list, 7, 1_000 + RECENT_KEEP_MS - 1));
        assert!(!cooling(&list, 7, 1_000 + RECENT_KEEP_MS));
        assert!(!cooling(&list, 9, 1_000));
    }

    #[test]
    fn the_backoff_doubles_and_is_capped() {
        assert_eq!(backoff(6_000, 0), 6_000);
        assert_eq!(backoff(6_000, 1), 12_000);
        assert_eq!(backoff(6_000, 3), 48_000);
        assert_eq!(backoff(6_000, 40), backoff(6_000, 16));
        assert_eq!(backoff(u32::MAX, 1), u32::MAX, "saturates");
        assert!((59_000..=61_000).contains(&jittered(backoff(6_000, 5)).as_millis()));
    }

    #[test]
    fn server_rejoin_falls_back_to_place_when_flagged() {
        let srv = LaunchTarget::Server { place_id: 1818, job_id: "job-1".into() };
        let r = |target: &LaunchTarget, fallback_place| Rejoin {
            from: "i".into(),
            account_id: 1,
            target: target.clone(),
            rejoins: 1,
            cause: CrashKind::Disconnect,
            fallback_place,
            policy: Policy::Rejoin,
            last_server: None,
            rescue: None,
            outage: false,
        };
        assert_eq!(effective_target(&r(&srv, false), false), srv);
        assert_eq!(effective_target(&r(&srv, true), true), LaunchTarget::Place { place_id: 1818, launch_data: None });
        let place = LaunchTarget::Place { place_id: 1818, launch_data: Some("hi".into()) };
        assert_eq!(effective_target(&r(&place, true), false), place, "non-Server targets stay untouched");

        let last = LaunchTarget::Server { place_id: 1818, job_id: "job-2".into() };
        let lost = Rejoin { last_server: Some(last.clone()), ..r(&place, true) };
        assert_eq!(effective_target(&lost, true), last, "the account opted in");
        assert_eq!(effective_target(&lost, false), place);
        assert_eq!(effective_target(&Rejoin { cause: CrashKind::Crash, ..lost.clone() }, true), place, "a crash keeps its target");

        let siblings = LaunchTarget::Server { place_id: 1919, job_id: "job-3".into() };
        let rescued = Rejoin { rescue: Some(siblings.clone()), ..lost };
        assert_eq!(effective_target(&rescued, true), siblings, "a failed teleport follows its siblings first");
        assert_eq!(effective_target(&Rejoin { last_server: None, ..rescued }, false), siblings);
    }

    #[test]
    fn disconnects_follow_auto_rejoin_and_the_rest_auto_restart() {
        let v = |auto_rejoin, auto_restart_on_crash| Settings { auto_rejoin, auto_restart_on_crash, ..Settings::default() };
        assert!(enabled(&v(true, false), CrashKind::Disconnect));
        assert!(!enabled(&v(true, false), CrashKind::Crash) && !enabled(&v(true, false), CrashKind::Hang));
        assert!(enabled(&v(false, true), CrashKind::Crash) && enabled(&v(false, true), CrashKind::Hang));
        assert!(!enabled(&v(false, true), CrashKind::Disconnect));
        assert!(!enabled(&v(true, true), CrashKind::Mem));
        assert!(enabled(&Settings { mem_restart_mb: 4_096, ..Settings::default() }, CrashKind::Mem));
    }
}

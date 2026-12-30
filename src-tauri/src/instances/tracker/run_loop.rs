use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use super::layout::{do_places, plan_layout};
use super::persistence::restore;
use super::state::{auth_failed, challenged, closed};
use super::{Live, Tracker, client_of};
use crate::instances::limits;
use crate::instances::logwatch;
use crate::instances::process;
use crate::instances::rejoin;
use crate::instances::resize;
#[cfg(windows)]
use crate::instances::stray_sound;
use crate::instances::tuner;
use crate::instances::window;
use crate::model::{AccountSummary, CrashKind, Instance, InstanceState, Limits, WindowLayout, WindowTitles};
use crate::one_at_a_time::OneAtATime;

impl Tracker {
    pub fn first_arrived(&self, has_window: &dyn Fn(u32) -> bool) -> Vec<u32> {
        let waiting: Vec<(String, u32)> = self
            .entries()
            .iter()
            .filter(|e| !e.window_seen && e.inst.state.arrived())
            .filter_map(|e| client_of(e).map(|(pid, _)| (e.inst.id.clone(), pid)))
            .collect();
        let seen: Vec<(String, u32)> = waiting.into_iter().filter(|&(_, pid)| has_window(pid)).collect();
        let mut entries = self.entries();
        seen.into_iter()
            .filter(|(id, pid)| {
                let Some(e) = entries.iter_mut().find(|e| e.inst.id == *id && e.inst.pid == *pid && !e.window_seen)
                else {
                    return false;
                };
                e.window_seen = true;
                true
            })
            .map(|(_, pid)| pid)
            .collect()
    }

    pub fn spawn(app: AppHandle) {
        restore(&app);
        resize::start();
        std::thread::spawn(window::recover);
        tauri::async_runtime::spawn(async move {
            let mut tick: u64 = 0;
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                tick += 1;
                let handle = app.clone();
                let (moved, rejoins, throttle_moved, tuned) = tauri::async_runtime::spawn_blocking(move || {
                    let s = handle.state::<crate::App>();
                    let v = settings_or_default(&s);
                    let user_of = |account_id| {
                        s.db.account(account_id)
                            .inspect_err(|e| {
                                if !matches!(e, crate::error::AppError::NotFound) {
                                    log::debug!("tracker: could not read account {account_id}, wrong-account check off: {e}");
                                }
                            })
                            .ok()
                            .map(|a| a.user_id)
                    };
                    let dir = logwatch::logs_dir();
                    if dir.is_none() {
                        static ONCE: std::sync::Once = std::sync::Once::new();
                        ONCE.call_once(|| log::warn!("LOCALAPPDATA not set: Roblox client logs can't be followed"));
                    }
                    let moved = s.tracker.poll(dir.as_deref(), &Live, &user_of, crate::commands::now_ms());
                    s.multi.release_if(|| !s.tracker.any_running());
                    let clients = s.tracker.clients();
                    resize::set_clients(clients.iter().map(|c| c.1).collect());
                    crate::instances::frames::sync(v.frame_timing, &clients.iter().map(|c| c.1).collect::<Vec<_>>());
                    let was_held: Vec<String> = if v.mem_throttle.mb > 0 { s.tracker.list().into_iter().filter(|i| i.throttled).map(|i| i.id).collect() } else { Vec::new() };
                    let (held, throttle_moved) = s.tracker.throttle(v.mem_throttle.mb, crate::commands::now_ms());
                    let tuned = tuner::tick(&s, &v, tick);
                    let (plan, bases) = if clients.is_empty() { Default::default() } else { limits::plan_now(&s, &v, &clients, &held) };
                    let capped = |id: &String| plan.iter().any(|p| p.0 == *id && p.3.cpu_cap.is_some());
                    for i in held.iter().filter(|id| !was_held.contains(id) && capped(id)).filter_map(|id| s.tracker.get(id)) {
                        crate::activity::record(&handle, Some(i.account_id), Some(&i.id), crate::model::ActivityKind::Throttled, None);
                        crate::discord::throttled(&handle, i.account_id);
                    }
                    s.limiter.sync(&plan);
                    s.limiter.lease(&bases);
                    let in_force = s.limiter.in_force();
                    let throttle_moved = s.tracker.set_in_force(&in_force) || throttle_moved;
                    let throttle_moved = s.tracker.set_tuned(&s.tuner.tuned(&plan, &bases, &in_force)) || throttle_moved;
                    let played = if clients.is_empty() || v.close_after_h == 0 { Vec::new() } else { limits::played(&s) };
                    let throttle_moved = s.tracker.set_next(&v, &played) || throttle_moved;
                    for pid in s.tracker.first_arrived(&|pid| {
                        #[cfg(target_os = "linux")]
                        {
                            process::main_window(pid).is_some() || (!window::can_enumerate() && process::start_time(pid).is_some())
                        }
                        #[cfg(not(target_os = "linux"))]
                        {
                            process::main_window(pid).is_some()
                        }
                    }) {
                        apply_launch_steps(&handle, &s, &v, &clients, pid);
                    }
                    #[cfg(windows)]
                    if tick.is_multiple_of(2) {
                        stray_sound::tick(&handle, &s, &v);
                    }
                    #[cfg(windows)]
                    if tick.is_multiple_of(5) {
                        crate::instances::places::tick(&s, &v);
                    }
                    static SWEEPING: AtomicBool = AtomicBool::new(false);
                    if !clients.is_empty() && let Some(sweeping) = OneAtATime::start(&SWEEPING) {
                        let size = (v.micro_width, v.micro_height);
                        let list: Vec<_> = clients.iter().map(|c| (c.1, s.tracker.get(&c.0).filter(|i| i.micro).map(|i| i.micro_size.unwrap_or(size)))).collect();
                        tauri::async_runtime::spawn_blocking(move || {
                            let _sweeping = sweeping;
                            #[cfg(windows)]
                            window::sweep(&list, v.borderless_windows);
                            #[cfg(not(windows))]
                            window::sweep(&list);
                        });
                    }
                    static RETITLING: AtomicBool = AtomicBool::new(false);
                    if tick.is_multiple_of(2) && ((v.window_titles != WindowTitles::Off && !clients.is_empty()) || window::retitled()) && let Some(retitling) = OneAtATime::start(&RETITLING) {
                        let accounts = if v.window_titles == WindowTitles::Off { Vec::new() } else { s.db.accounts().unwrap_or_default() };
                        let insts = s.tracker.list();
                        let want: Vec<_> = clients
                            .iter()
                            .map(|c| {
                                let title = insts.iter().find(|i| i.id == c.0).and_then(|i| {
                                    let a = accounts.iter().find(|a| a.id == i.account_id)?;
                                    window_title(v.window_titles, a, i.place_id.and_then(|p| crate::commands::browse::cached_game_name(&s, p)).as_deref(), v.streamer_mode)
                                });
                                (c.1, title)
                            })
                            .collect();
                        tauri::async_runtime::spawn_blocking(move || {
                            let _retitling = retitling;
                            window::retitle(&want);
                        });
                    }
                    static STUCK_CHECKING: AtomicBool = AtomicBool::new(false);
                    if v.stuck_detect && tick.is_multiple_of(60) && let Some(checking) = OneAtATime::start(&STUCK_CHECKING) {
                        let candidates = s.tracker.stuck_candidates(crate::commands::now_ms());
                        if !candidates.is_empty() {
                            let app = handle.clone();
                            tauri::async_runtime::spawn(async move {
                                let _checking = checking;
                                let s = app.state::<crate::App>();
                                for (id, account_id) in candidates {
                                    let Ok(a) = s.db.account(account_id) else { continue };
                                    if let Some(p) = crate::commands::accounts::own_presence(&s, &a).await {
                                        s.tracker.stuck_seen(&id, p.kind, crate::commands::now_ms());
                                    }
                                }
                            });
                        }
                    }
                    if tick.is_multiple_of(10) && !clients.is_empty() {
                        let mb = |pid, t0| crate::instances::metrics::read(pid, t0).map(|r| r.private >> 20);
                        let (profiles, rules) = (s.db.account_profiles().unwrap_or_default(), s.db.game_rules().unwrap_or_default());
                        let rule = |i: &Instance| rules.get(&i.universe_id?)?.profile.mem_restart_mb;
                        let limit = |i: &Instance| profiles.get(&i.account_id).and_then(|p| p.mem_restart_mb).or_else(|| rule(i)).unwrap_or(v.mem_restart_mb);
                        s.tracker.check_memory(&limit, !s.bulk.any_launching(), &mb);
                        let protected = |now| {
                            let mut skip = s.tracker.free(&limits::played(&s), now);
                            let front = process::foreground_pid();
                            skip.extend(clients.iter().filter(|c| Some(c.1) == front).map(|c| c.0.clone()));
                            skip
                        };
                        if v.restart_every_h > 0 || v.close_after_h > 0 {
                            let now = crate::commands::now_ms();
                            let skip = protected(now);
                            s.tracker.check_uptime(v.restart_every_h, now, &skip, s.bulk.any_launching());
                            for id in s.tracker.close_due(v.close_after_h, now, &skip) {
                                log::info!("instance {id} closed: its run reached {} h", v.close_after_h);
                                let handle = handle.clone();
                                tauri::async_runtime::spawn(async move {
                                    if let Err(e) = crate::commands::instances::close_timed(&handle, &id, |name| tr!("{name} was closed: its run reached the time set in Settings.", name = name), "timer").await {
                                        log::warn!("instance {id} not closed on its timer: {e}");
                                    }
                                });
                            }
                        } else {
                            s.tracker.check_uptime(0, 0, &[], false);
                        }
                        static PRESSURE: std::sync::LazyLock<Mutex<crate::discord::Sustained>> = std::sync::LazyLock::new(Default::default);
                        let mut pressure = PRESSURE.lock().unwrap_or_else(|e| e.into_inner());
                        let limit = f64::from(v.mem_pressure_close_pct);
                        let over = limit > 0.0 && !s.bulk.any_launching() && s.metrics.system().is_some_and(|u| u.mem_total_mb > 0.0 && u.mem_used_mb / u.mem_total_mb * 100.0 >= limit);
                        if pressure.step(over, Instant::now(), Duration::from_secs(60)) {
                            *pressure = Default::default();
                            let skip = protected(crate::commands::now_ms());
                            let keep: Vec<i64> = s.db.accounts().unwrap_or_default().iter().filter(|a| a.main).map(|a| a.id).collect();
                            if let Some(id) = s.tracker.newest_closable(&skip, &keep) {
                                let pct = v.mem_pressure_close_pct;
                                log::info!("instance {id} closed: the PC's memory stayed over {pct}% for a minute");
                                let handle = handle.clone();
                                tauri::async_runtime::spawn(async move {
                                    if let Err(e) = crate::commands::instances::close_timed(&handle, &id, |name| tr!("{name} was closed: this PC's memory stayed over {pct}%.", name = name, pct = pct), "memory").await {
                                        log::warn!("instance {id} not closed under memory pressure: {e}");
                                    }
                                });
                            }
                        }
                    }
                    if v.clean_logs
                        && tick % 3600 == 30
                        && let Some(dir) = logwatch::logs_dir()
                    {
                        let done = logwatch::clean(&dir, &s.tracker.live_logs());
                        log::info!("cleaned {} Roblox logs ({} MB)", done.files, done.bytes >> 20);
                    }
                    let every_minute = tick.is_multiple_of(60);
                    for (account, visit) in s.tracker.take_servers(every_minute) {
                        if let Err(e) = s.db.add_server(account, &visit) {
                            log::warn!("could not record a server of account {account}: {e}");
                            s.tracker.keep_server(account, visit);
                        }
                    }
                    let now = crate::commands::now_ms();
                    let played = s.tracker.take_playtime(now, every_minute);
                    if !played.is_empty()
                        && let Err(e) = s.db.add_playtime(&played, now)
                    {
                        log::warn!("could not record playtime: {e}");
                        s.tracker.keep_playtime(played);
                    }
                    for mut c in s.tracker.take_crashes() {
                        c.clues.push_str(&format!("; RoALT's limits at the end: {}", s.limiter.at_end(&c.instance_id, c.pid)));
                        log::warn!(
                            "instance {} of account {} ended: {:?}, given up on after {} s (gone after {:?} ms), place {:?}, reason {:?}",
                            c.instance_id,
                            c.account_id,
                            c.kind,
                            c.uptime_ms / 1000,
                            c.died_after_ms,
                            c.place_id,
                            c.reason
                        );
                        let row = crate::storage::NewCrash {
                            instance_id: &c.instance_id,
                            account_id: c.account_id,
                            kind: c.kind,
                            at: c.at,
                            uptime_ms: c.uptime_ms,
                            reason: c.reason.as_deref(),
                            place_id: c.place_id,
                            log_path: c.log.as_ref().and_then(|p| p.to_str()),
                        };
                        if let Err(e) = s.db.add_crash(&row) {
                            log::warn!("could not record the end of instance {}: {e}", c.instance_id);
                        }
                        if !matches!(c.kind, CrashKind::Mem | CrashKind::Timed) {
                            let handle = handle.clone();
                            std::thread::spawn(move || {
                                let verdict = crate::instances::autopsy::report(&c);
                                match handle.state::<crate::App>().db.set_crash_verdict(&c.instance_id, verdict.code()) {
                                    Ok(()) => crate::commands::instances_changed(&handle),
                                    Err(e) => log::warn!("could not record the autopsy's verdict for instance {}: {e}", c.instance_id),
                                }
                            });
                        }
                    }
                    s.tracker.persist(&s.db, tick.is_multiple_of(10));
                    tuner::stamp();
                    (moved, s.tracker.take_rejoins(), throttle_moved, tuned)
                })
                .await
                .unwrap_or_else(|e| {
                    log::error!("tracker poll failed: {e}");
                    Default::default()
                });
                for t in &moved {
                    let (b, a) = (&t.before, &t.after);
                    if b.state != a.state || b.note != a.note {
                        let problem =
                            a.state == InstanceState::Disconnected || a.note.as_ref().is_some_and(|n| *n != closed());
                        let level = if problem { log::Level::Warn } else { log::Level::Info };
                        let note = a.note.as_deref().unwrap_or("");
                        log::log!(
                            level,
                            "instance {} of account {}: {:?} -> {:?} {note}",
                            a.id,
                            a.account_id,
                            b.state,
                            a.state
                        );
                        let bulk = &app.state::<crate::App>().bulk;
                        if a.note != b.note && a.note.as_ref().is_some_and(|n| *n == challenged()) {
                            crate::commands::sign_in::client_sign_in(
                                &app,
                                &app.state::<crate::App>(),
                                a.account_id,
                                false,
                            );
                        }
                        if a.note != b.note && a.note.as_ref().is_some_and(|n| *n == auth_failed()) {
                            bulk.refused();
                        } else if a.state == InstanceState::InGame && b.state != InstanceState::InGame {
                            bulk.got_through();
                            rejoin::got_through(&app);
                            crate::commands::sign_in::client_sign_in(
                                &app,
                                &app.state::<crate::App>(),
                                a.account_id,
                                true,
                            );
                        }
                    }
                }
                crate::instances::multi::note(&app, &moved);
                if moved
                    .iter()
                    .any(|t| t.after.state == InstanceState::Exited && t.before.state != InstanceState::Exited)
                {
                    crate::commands::instances::sweep_tray_copies(&app);
                }
                rejoin::handle(&app, rejoins);
                if !moved.is_empty() || throttle_moved {
                    crate::commands::instances_changed(&app);
                    crate::activity::transitions(&app, &moved);
                    crate::discord::transitions(&app, &moved);
                }
                rejoin::end_outage_if_idle(&app);
                for (about, alert) in tuned.alerts {
                    crate::discord::notify(&app, about.as_slice(), alert);
                }
                if tuned.view {
                    let _ = app.emit("tuner://changed", ());
                }
                if tuned.costs {
                    let _ = app.emit("tuner://costs", ());
                }
            }
        });
    }
}

pub(crate) fn window_title(
    mode: WindowTitles,
    a: &AccountSummary,
    game: Option<&str>,
    streamer: bool,
) -> Option<String> {
    let name = match mode {
        WindowTitles::Off => return None,
        _ if streamer => crate::launcher::bulk::shown_name(a, true),
        WindowTitles::Alias => crate::launcher::bulk::name_of(a),
        WindowTitles::Username => a.username.clone(),
    };
    let cap = |t: &str| t.chars().take(60).collect::<String>();
    Some(match game {
        Some(g) => format!("{} · {} - Roblox", cap(&name), cap(g)),
        None => format!("{} - Roblox", cap(&name)),
    })
}

fn settings_or_default(s: &crate::App) -> crate::model::Settings {
    static SETTINGS_BAD: AtomicBool = AtomicBool::new(false);
    match s.db.settings() {
        Ok(v) => {
            SETTINGS_BAD.store(false, Ordering::Relaxed);
            v
        }
        Err(e) => {
            if !SETTINGS_BAD.swap(true, Ordering::Relaxed) {
                log::warn!("tracker: could not read settings, using defaults: {e}");
            }
            crate::model::Settings::default()
        }
    }
}

fn apply_launch_steps(
    handle: &AppHandle,
    s: &crate::App,
    v: &crate::model::Settings,
    clients: &[(String, u32, u64, Limits)],
    pid: u32,
) {
    let id = clients.iter().find(|(_, client_pid, ..)| *client_pid == pid).map(|(id, ..)| id.clone());
    let inst = id.as_deref().and_then(|id| s.tracker.get(id));
    if inst.as_ref().is_some_and(|i| i.held) {
        log::info!("client {pid}: arrived while you control it; only its sound is set");
        tauri::async_runtime::spawn_blocking(move || crate::instances::audio::set_mute(pid, false));
        return;
    }
    let account = inst.as_ref().and_then(|i| s.db.account(i.account_id).ok());
    let own = account.as_ref().and_then(|a| a.profile.as_ref());
    let rule = inst.as_ref().and_then(|i| s.db.game_rule_for(i));
    let mine = crate::performance::layered(v, rule.as_ref(), own);
    let full_quality = inst.as_ref().is_some_and(|i| limits::played(s).contains(&i.account_id));
    let size = (mine.micro_width, mine.micro_height);
    let (places, round) = match (full_quality, id.as_deref(), inst.as_ref()) {
        (false, Some(id), Some(inst)) => plan_layout(handle, s, v, Some((id, pid, inst.account_id))),
        _ => (Vec::new(), 0),
    };
    #[cfg(windows)]
    let back = inst
        .as_ref()
        .and_then(|i| Some((i.id.clone(), i.account_id, crate::instances::places::place_for(s, v, i.account_id)?)));
    let layout_app = handle.clone();
    let in_layout = !full_quality && v.window_layout != WindowLayout::Off;
    let visible = matches!(process::main_window(pid), Some((_, false)));
    let tiny = id.filter(|id| {
        !in_layout && visible && mine.tiny_on_launch && !full_quality && s.tracker.set_micro(id, Some(size))
    });
    let minimize = mine.minimize_on_launch && !full_quality;
    let group_mute = account.as_ref().and_then(|a| crate::storage::group_mute(a, &s.db.groups().ok()?));
    let mute = !full_quality
        && crate::performance::mute_for(v, rule.as_ref(), group_mute, own, account.as_ref().is_some_and(|a| a.main));
    log::info!(
        "client {pid}: arrived; placing {} window(s), making it tiny: {}, minimizing it: {minimize}, muting it: {mute}",
        places.len(),
        tiny.is_some()
    );
    tauri::async_runtime::spawn_blocking(move || {
        do_places(&layout_app, places, 1, round);
        #[cfg(windows)]
        if let Some((id, account, place)) = back {
            if tiny.is_some() {
                crate::instances::places::put_back(&id, account, pid, place.before_tiny());
            } else if crate::instances::places::put_back(&id, account, pid, place) {
                layout_app.state::<crate::App>().tracker.set_micro(&id, place.small);
            }
        }
        if let Some(id) = tiny
            && let Err(e) = window::micro(&id, pid, true, size)
        {
            log::debug!("instance {id}: not made tiny at launch: {e}");
        }
        if minimize {
            window::hide_on_launch(pid);
        }
    });
    #[cfg(windows)]
    let app = handle.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let found = crate::instances::audio::set_mute(pid, mute);
        if !found {
            log::info!("client {pid}: no audio session found to set muted: {mute}");
        }
        #[cfg(windows)]
        if found {
            stray_sound::set(&app.state::<crate::App>().db, pid, mute);
        }
    });
}

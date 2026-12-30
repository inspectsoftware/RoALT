#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use app_window::{main_only, on_window_event};
use data_location::data_dir;
#[cfg(target_os = "linux")]
use startup::configure_desktop_graphics;
use startup::{LOG_DIR, fatal, init, panic_hook};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

use crate::error::Result;
use crate::vault::{Secret, cookie_aad};

pub(crate) use app_window::{cdp_args, hide_main, main_shown, set_main_shown};
pub use data_location::{
    DB_FILE, DB_FILES, Location, data_dir_overridden, default_dir, move_target, restrict_file_to_user,
    restrict_to_user, same_dir, write_location,
};
pub(crate) use startup::vault_held_open;

#[macro_use]
mod i18n;
mod activity;
mod app_window;
mod autobackup;
mod bench;
mod browse;
mod commands;
mod cookie_export;
mod data_location;
mod diagnostics;
mod discord;
mod error;
mod hotkeys;
mod http;
mod instances;
mod launcher;
mod mcp;
mod model;
mod mods;
mod network;
mod news;
mod one_at_a_time;
mod online;
mod os_checks;
mod performance;
mod platform;
mod preflight;
mod qa;
mod remote;
mod roblox_api;
mod rolimons;
mod rpc;
mod self_update;
mod session;
mod shortcuts;
mod splash;
mod startup;
mod storage;
mod timetable;
mod tray;
mod vault;
mod watch;
mod watchdog;
mod webview;

#[cfg(windows)]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

pub struct App {
    pub db: storage::Db,
    pub vault: vault::Vault,
    pub api: roblox_api::Client,
    pub data_dir: PathBuf,
    pub copied: Mutex<Option<Secret>>,
    pub tracker: instances::Tracker,
    pub multi: instances::multi::Multi,
    pub limiter: instances::limits::Limiter,
    pub tuner: instances::tuner::Tuner,
    pub metrics: instances::metrics::Sampler,
    pub bulk: launcher::bulk::Bulk,
    pub discord: discord::Discord,
    pub update: launcher::update::Updater,
    pub self_update: self_update::SelfUpdater,
    pub network: network::Network,
    pub shutdown: Mutex<Option<i64>>,
    pub close_at: Mutex<Option<i64>>,
    pub rotated_later: Mutex<Vec<(i64, vault::Secret)>>,
    pub remote: remote::Remote,
}

impl App {
    pub fn store_rotated(&self, account_id: i64, cookie: Secret) {
        if self.vault.is_locked() {
            self.rotated_later.lock().unwrap_or_else(|e| e.into_inner()).push((account_id, cookie));
            return;
        }
        match self.save_cookie(account_id, &cookie) {
            Ok(()) => log::info!("stored rotated cookie for account {account_id}"),
            Err(e) => log::warn!("could not store rotated cookie for account {account_id}: {e}"),
        }
    }

    pub fn save_cookie(&self, account_id: i64, cookie: &Secret) -> Result<()> {
        let (user_id, _) = self.db.account_cookie(account_id)?;
        let blob = self.vault.encrypt(&cookie_aad(user_id), cookie.expose().as_bytes())?;
        self.db.set_cookie(account_id, &blob)
    }

    pub fn store_rotated_later(&self) {
        let later = std::mem::take(&mut *self.rotated_later.lock().unwrap_or_else(|e| e.into_inner()));
        later.into_iter().for_each(|(id, cookie)| self.store_rotated(id, cookie));
    }
}

pub(crate) fn exit_cleanup(app: &AppHandle) {
    instances::tuner::lease_release();
    instances::remote_input::release_now(Duration::from_millis(500));
    let Some(s) = app.try_state::<App>() else { return };
    #[cfg(windows)]
    instances::window::restore_frames(s.tracker.clients().into_iter().map(|(_, pid, _, _)| pid));
    s.tracker.persist(&s.db, true);
    let now = commands::now_ms();
    let own_shutdown = *s.shutdown.lock().unwrap_or_else(|e| e.into_inner());
    s.remote.goodbye_at_exit(remote::offline::Goodbye::at_exit(session::ending(), own_shutdown, now));
    if let Err(e) = s.db.add_playtime(&s.tracker.take_playtime(now, true), now) {
        log::warn!("could not record playtime at exit: {e}");
    }
    s.limiter.release_all();
    instances::frames::stop();
    cookie_export::delete_all();
    launcher::client_settings::restore(&s.db);
    launcher::flags::restore();
    #[cfg(target_os = "linux")]
    launcher::client::cleanup_profile_secrets();
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some(mcp::ARG) {
        std::process::exit(mcp::bridge());
    }
    watchdog::wait_for_previous();
    webview::clear_webview2_env();
    #[cfg(target_os = "linux")]
    configure_desktop_graphics();
    i18n::set("");
    let (data_dir, moved_from) = data_dir().unwrap_or_else(|e| fatal(&e));
    if let Err(e) = std::fs::create_dir_all(&data_dir) {
        fatal(&tr!("RoALT can't create its data folder {path}: {why}", path = data_dir.display(), why = e));
    }
    let log_dir = data_dir.join("logs");
    let _ = std::fs::create_dir_all(&log_dir);
    let _ = LOG_DIR.set(log_dir.clone());

    let log_builder = tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(Target::new(TargetKind::Folder { path: log_dir, file_name: Some("roalt".into()) }))
        .level(log::LevelFilter::Info)
        .level_for("roalt", log::LevelFilter::Debug)
        .max_file_size(5 << 20)
        .rotation_strategy(RotationStrategy::KeepSome(5));
    #[cfg(debug_assertions)]
    let log_builder = log_builder.target(Target::new(TargetKind::Webview));

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            let background = args.iter().any(|a| a == mcp::START_ARG);
            if commands::launching::open_link(app, args) && !background {
                tray::show_main(app);
            }
        }))
        .plugin(log_builder.build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, key, e| {
                    if e.state != ShortcutState::Pressed {
                        return;
                    }
                    if commands::settings::is_panic_key(key) {
                        tray::kill_all(app);
                    } else if let Some(id) = hotkeys::id_of(key) {
                        tray::on_menu(app, &id);
                    }
                })
                .build(),
        )
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_filter(|label| label == "main")
                .skip_initial_state("main")
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(move |app| {
            panic_hook();
            if let Err(message) = init(app, &data_dir, moved_from.as_deref()) {
                fatal(&message);
            }
            Ok(())
        })
        .on_window_event(on_window_event)
        .invoke_handler(main_only(tauri::generate_handler![
            commands::vault::vault_status,
            commands::app::mcp_exe,
            commands::vault::vault_unlock,
            commands::vault::vault_lock,
            commands::vault::vault_set_mode,
            commands::vault::vault_recover,
            commands::vault::vault_recovery_create,
            commands::vault::vault_recovery_save,
            commands::vault::vault_recovery_copy,
            commands::vault::app_activity,
            splash::splash_done,
            commands::accounts::accounts_list,
            commands::sign_in::account_add_cookie,
            commands::cookies::accounts_import_cookies,
            commands::cookies::accounts_import_ram,
            commands::sign_in::account_add_login,
            commands::sign_in::account_sign_in_again,
            commands::accounts::account_update,
            commands::accounts::accounts_reorder,
            commands::accounts::accounts_remove,
            commands::sign_in::accounts_validate,
            commands::accounts::accounts_robux,
            commands::accounts::accounts_befriend,
            commands::sign_in::accounts_sign_out_others,
            commands::cookies::account_reveal_cookie,
            commands::cookies::account_copy_cookie,
            commands::cookies::accounts_export_cookies,
            commands::cookies::cookie_export_delete,
            commands::cookies::cookie_export_reveal,
            commands::accounts::account_info,
            commands::accounts::accounts_headshots,
            commands::accounts::accounts_presence,
            browse::browse_open,
            browse::browse_bounds,
            browse::browse_card,
            browse::browse_nav,
            browse::browse_close,
            commands::history::playtime_list,
            commands::browse::games_popular,
            commands::browse::games_search,
            commands::launching::target_parse,
            commands::launching::take_pending_link,
            commands::limiteds::market_items,
            commands::limiteds::asset_thumbnails,
            commands::launching::mods_list,
            commands::launching::mods_import,
            commands::launching::mods_export,
            commands::launching::mods_export_name,
            commands::launching::mods_remove,
            commands::launching::mods_set_on,
            commands::launching::mods_reorder,
            commands::launching::user_lookup,
            commands::launching::launch,
            commands::favourites::favourites_list,
            commands::favourites::favourite_save,
            commands::favourites::favourite_remove,
            commands::favourites::favourites_reorder,
            commands::servers::join_candidates,
            commands::instances::instances_list,
            commands::instances::instance_close,
            commands::instances::instance_move,
            commands::sign_in::account_login_cancel,
            commands::instances::instances_close_all,
            commands::instances::instances_clear_ended,
            commands::limits::instance_set_limits,
            commands::limits::instances_apply_limits,
            commands::limits::instance_trim,
            commands::limits::instance_set_anti_afk,
            commands::limits::accounts_set_anti_afk,
            commands::client_windows::instance_take_control,
            commands::performance::instances_metrics,
            commands::performance::system_usage,
            commands::performance::own_usage,
            commands::limits::cpu_topology,
            commands::instances::instance_stop_relaunch,
            commands::instances::instances_retry_relaunch,
            commands::instances::relaunch_outage,
            commands::history::away_report,
            commands::history::away_dismiss,
            preflight::preflight,
            os_checks::os_checks,
            os_checks::os_fix,
            shortcuts::favourite_shortcut,
            commands::client_windows::instance_thumbnail,
            commands::client_windows::instance_thumbs,
            commands::client_windows::instance_show,
            commands::client_windows::instances_show_all,
            commands::client_windows::instance_micro,
            commands::client_windows::instances_tile,
            commands::client_windows::layout_preview,
            commands::client_windows::monitors,
            commands::settings::rpc_preview,
            commands::client_windows::layout_preview_stop,
            commands::limits::bandwidth_status,
            commands::limits::bandwidth_apply,
            commands::performance::frame_timing_status,
            commands::performance::frame_timing_allow,
            commands::instances::multi_instance_status,
            commands::instances::multi_instance_set,
            commands::instances::multi_instance_take_over,
            commands::instances::roblox_close_all,
            commands::app::window_to_tray,
            commands::app::app_quit,
            commands::instances::panic_kill,
            commands::history::crashes_list,
            commands::app_data::diagnostics_text,
            commands::app_data::diagnostics_save,
            commands::history::server_history,
            commands::history::server_history_recent,
            commands::history::crash_open_log,
            commands::settings::discord_get,
            commands::settings::discord_set,
            commands::settings::discord_test,
            commands::launching::bulk_launch,
            commands::launching::bulk_cancel,
            commands::launching::bulk_current,
            commands::servers::servers_list,
            commands::servers::servers_emptiest,
            commands::browse::game_info,
            commands::browse::game_stats,
            commands::limiteds::account_value,
            commands::limiteds::accounts_values,
            commands::accounts::account_info_cached,
            commands::browse::player_stats,
            commands::limiteds::player_value,
            commands::servers::target_place,
            commands::launching::roblox_client,
            commands::launching::roblox_install,
            commands::app::news,
            commands::app::extras,
            commands::app::online_ping,
            commands::app::self_update_status,
            commands::app::self_update_check,
            commands::app::qa_status,
            commands::app::qa_sign_in,
            commands::app::qa_code_start,
            commands::app::qa_code_finish,
            commands::app::qa_sign_out,
            commands::app::qa_back_to_stable,
            commands::app::self_update_install,
            commands::app_data::data_dir_info,
            commands::app_data::data_dir_open,
            commands::app_data::data_dir_move,
            commands::app_data::logs_open,
            commands::app_data::logs_clean,
            commands::app_data::browser_data_reset,
            commands::app_data::debug_tail,
            commands::app_data::debug_log,
            commands::settings::background_set,
            commands::settings::background_clear,
            commands::settings::background_get,
            commands::timers::shutdown_schedule,
            commands::timers::shutdown_cancel,
            commands::timers::shutdown_status,
            commands::timers::close_at_schedule,
            commands::timers::close_at_cancel,
            commands::timers::close_at_status,
            commands::timetable::timetable_list,
            commands::timetable::timetable_save,
            commands::timetable::timetable_remove,
            commands::favourites::favourite_apply_profile,
            commands::servers::private_servers_list,
            commands::accounts::robux_transactions,
            commands::accounts::robux_totals,
            commands::history::playtime_days,
            commands::history::crashes_export,
            commands::history::activity_list,
            commands::history::activity_export,
            commands::history::playtime_export,
            commands::accounts::groups_list,
            commands::accounts::group_save,
            commands::accounts::group_remove,
            commands::accounts::group_clear_overrides,
            commands::backups::backup_export,
            commands::backups::backup_import,
            commands::backups::config_export,
            commands::backups::config_preview,
            commands::backups::config_import,
            commands::backups::auto_backup_status,
            commands::backups::auto_backup_set,
            commands::backups::auto_backup_run,
            commands::backups::auto_backup_test,
            commands::performance::performance_profile,
            commands::performance::game_rules,
            commands::performance::game_rule_set,
            commands::performance::game_rule_remove,
            commands::performance::performance_export,
            commands::performance::performance_read,
            commands::performance::performance_parse,
            commands::performance::performance_benchmark,
            commands::performance::performance_specs,
            commands::performance::performance_insights,
            commands::performance::gpu_adapters,
            commands::performance::insight_dismiss,
            commands::settings::settings_get,
            commands::settings::settings_set,
            commands::app::network_status,
            commands::remote::remote_status,
            commands::remote::remote_pair_start,
            commands::remote::remote_pair_cancel,
            commands::remote::remote_pair_approve,
            commands::remote::remote_device_revoke,
            commands::vault::security_events,
            commands::tuner::tuner_status,
            commands::tuner::tuner_log,
            commands::tuner::tuner_forget,
            commands::tuner::tuner_check,
            commands::tuner::tuner_ramp_start,
            commands::tuner::tuner_stop,
            commands::tuner::bench_status,
            commands::tuner::bench_start,
            commands::tuner::bench_stop,
            commands::tuner::bench_delete,
            commands::tuner::bench_estimate,
            commands::tuner::tuner_suggestion,
            commands::tuner::tuner_pick_remove,
            commands::app::self_verify,
            commands::app::network_ledger,
            commands::remote::remote_device_update,
            commands::remote::remote_device_scope,
            commands::remote::remote_schedule_cancel,
            commands::remote::remote_set_paused,
            commands::remote::remote_push_test,
            commands::remote::remote_plus_buy,
            commands::remote::remote_plus_enter,
            commands::remote::remote_plus_key,
            commands::remote::remote_plus_refresh,
            commands::remote::remote_plus_billing,
            commands::remote::remote_plus_release,
            commands::app::platform_caps,
            commands::app::macos_permissions,
            commands::app::macos_request_permission,
        ]))
        .build(tauri::generate_context!())
        .unwrap_or_else(|e| fatal(&tr!("RoALT failed to start: {why}", why = e)))
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            match &event {
                tauri::RunEvent::Reopen { has_visible_windows, .. } => {
                    if !has_visible_windows {
                        tray::show_main(app);
                    }
                }
                tauri::RunEvent::Opened { urls } => {
                    let args: Vec<String> = urls.iter().map(ToString::to_string).collect();
                    if commands::launching::open_link(app, args) {
                        tray::show_main(app);
                    }
                }
                _ => {}
            }
            if let tauri::RunEvent::ExitRequested { code, api, .. } = &event {
                watchdog::exiting();
                if browse::is_open() && *code != Some(tauri::RESTART_EXIT_CODE) {
                    api.prevent_exit();
                    let (handle, code) = (app.clone(), code.unwrap_or(0));
                    std::thread::spawn(move || {
                        browse::close(&handle);
                        handle.exit(code);
                    });
                    return;
                }
                commands::vault::clear_copied_cookie(app);
            }
            if let tauri::RunEvent::Exit = event {
                log::info!("shutting down");
                exit_cleanup(app);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::app_window::{Close, close_action};
    use super::data_location::{LOCATION, chosen_dir, remove_old_db};
    use super::*;
    use crate::error::AppError;
    use std::path::Path;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("roalt-datadir-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    #[test]
    fn closing_asks_only_while_clients_are_looked_after() {
        assert_eq!(close_action(true, true, true), Close::Hide, "the tray setting wins");
        assert_eq!(close_action(false, true, true), Close::Ask);
        assert_eq!(close_action(false, false, true), Close::BrowseFirst);
        assert_eq!(close_action(false, false, false), Close::Exit);
    }

    fn json(data_dir: &Path, moved_from: Option<&Path>) -> String {
        serde_json::to_string(&Location { data_dir: data_dir.into(), moved_from: moved_from.map(Into::into) }).unwrap()
    }

    #[test]
    fn location_json_picks_a_folder_with_a_database() {
        let tmp = temp_dir();
        let (default, moved, empty) = (tmp.join("default"), tmp.join("moved"), tmp.join("empty"));
        touch(&moved.join("roalt.db"));
        std::fs::create_dir_all(&empty).unwrap();
        let pick = |j: Option<&str>| chosen_dir(default.clone(), j).unwrap();

        assert_eq!(pick(None), (default.clone(), None));
        for bad in ["", "{", "[]", "null", r#"{"dataDir": 5}"#, r#"{"movedFrom": "C:\\x"}"#] {
            assert_eq!(pick(Some(bad)), (default.clone(), None), "{bad}");
        }
        assert_eq!(pick(Some(r#"{"dataDir": "relative\\moved"}"#)), (default.clone(), None));
        assert_eq!(pick(Some(&json(&default, Some(&moved)))), (default.clone(), None));
        for gone in [empty.clone(), tmp.join("gone")] {
            let err = chosen_dir(default.clone(), Some(&json(&gone, Some(&default)))).unwrap_err();
            assert!(err.contains(&gone.display().to_string()) && err.contains(LOCATION), "{err}");
        }

        assert_eq!(pick(Some(&json(&moved, None))), (moved.clone(), None));
        assert_eq!(pick(Some(&json(&moved, Some(&default)))), (moved.clone(), Some(default.clone())));
        let extra = format!(r#"{{"dataDir": {}, "later": true}}"#, serde_json::to_string(&moved).unwrap());
        assert_eq!(pick(Some(&extra)), (moved.clone(), None));
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn move_targets() {
        let tmp = temp_dir();
        let current = tmp.join("Current");
        touch(&current.join("roalt.db"));
        let refused = |p: &Path| matches!(move_target(&current, &p.display().to_string()), Err(AppError::Invalid(_)));

        assert!(matches!(move_target(&current, "relative/folder"), Err(AppError::Invalid(_))));
        assert!(matches!(move_target(&current, ""), Err(AppError::Invalid(_))));
        assert!(refused(&current));
        assert!(refused(&tmp.join("current")));
        assert!(refused(&tmp.join("current").join(".")));
        assert!(refused(&current.join("sub")));
        assert!(refused(&tmp.join("other").join("..").join("CURRENT").join("sub")));
        for f in DB_FILES {
            let taken = tmp.join(format!("taken-{f}"));
            touch(&taken.join(f));
            assert!(refused(&taken), "{f}");
        }

        let new = tmp.join("a").join("..").join("new");
        assert_eq!(move_target(&current, &format!("  {}  ", new.display())).unwrap(), tmp.join("new"));
        let existing = tmp.join("existing");
        touch(&existing.join("notes.txt"));
        assert_eq!(move_target(&current, &existing.display().to_string()).unwrap(), existing);
        assert!(move_target(&current, &tmp.join("Current2").display().to_string()).is_ok());
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn a_finished_move_deletes_only_the_old_database() {
        let tmp = temp_dir();
        let (old, new) = (tmp.join("old"), tmp.join("new"));
        for f in DB_FILES.iter().chain(&["notes.txt", "logs/roalt.log", "webview/x", "snapshots/roalt-v1.db"]) {
            touch(&old.join(f));
            touch(&new.join(f));
        }
        let left = |dir: &Path| DB_FILES.iter().filter(|f| dir.join(f).exists()).count();

        assert!(remove_old_db(&new, &tmp.join("NEW").join(".")));
        assert_eq!(left(&new), DB_FILES.len());

        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let held = std::fs::File::options().read(true).share_mode(1).open(old.join(DB_FILE)).unwrap();
            assert!(!remove_old_db(&new, &old));
            assert_eq!(left(&old), 1);
            drop(held);
        }

        assert!(remove_old_db(&new, &old));
        assert_eq!(left(&old), 0);
        assert_eq!(left(&new), DB_FILES.len());
        assert!(
            old.join("notes.txt").exists() && old.join("logs/roalt.log").exists() && old.join("webview/x").exists()
        );
        assert!(!old.join("snapshots").exists() && new.join("snapshots/roalt-v1.db").exists());
        assert!(remove_old_db(&new, &old));
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}

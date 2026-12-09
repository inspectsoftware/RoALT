use std::time::{Duration, Instant};

use base64::Engine;
use serde_json::{Map, Value, json};
use tauri::{AppHandle, Manager};

use super::Session;
use super::tools::{HELD, text};
use crate::App;
use crate::instances::{afk, remote_input, window};
use crate::model::RemoteRole;
use crate::remote::dispatch;
use crate::remote::protocol::{RemoteCommand, RemoteEvent};

const USER_AWAY_MS: u32 = 10_000;
const FRESH_SHOT: Duration = Duration::from_millis(1_500);
const SHOT_POLL: Duration = Duration::from_millis(100);
const KEEP_HELD: Duration = Duration::from_millis(60);
const TAP: Duration = Duration::from_millis(80);
const SETTLE: Duration = Duration::from_millis(150);
const LOOK_STEPS: u32 = 8;
const LOOK_STEP: Duration = Duration::from_millis(16);
const JPEG_QUALITY: u8 = 80;

pub const KEY_NAMES: [&str; 17] = ["E", "F", "Q", "R", "G", "1", "2", "3", "4", "5", "6", "7", "8", "9", "Shift", "Tab", "Space"];
const KEY_SCANS: [u16; 17] = [0x12, 0x21, 0x10, 0x13, 0x22, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x2A, 0x0F, 0x39];

fn scan_of(name: &str) -> Option<u16> {
    KEY_NAMES.iter().position(|k| *k == name).map(|i| KEY_SCANS[i])
}

fn move_code(name: &str) -> Option<&'static str> {
    Some(match name {
        "W" => "KeyW",
        "A" => "KeyA",
        "S" => "KeyS",
        "D" => "KeyD",
        "Space" => "Space",
        _ => return None,
    })
}

fn num(args: &Map<String, Value>, key: &str) -> Result<f64, String> {
    args.get(key).and_then(Value::as_f64).filter(|v| v.is_finite()).ok_or_else(|| format!("Give {key} as a number."))
}

pub async fn run(app: &AppHandle, session: &Session, name: &str, args: &Map<String, Value>) -> Result<Vec<Value>, String> {
    let id = args.get("id").and_then(Value::as_str).ok_or("Give the client's instance id from `status`.")?.to_owned();
    let s = app.state::<App>();
    let inst = s.tracker.list().into_iter().find(|i| i.id == id).ok_or("No client has that id. Call `status`.")?;
    if inst.held {
        return Err(HELD.to_owned());
    }
    let client = s.tracker.window_client(&id).ok_or("That client has no window yet.")?;
    if name == "screenshot" {
        let width = args.get("width").and_then(Value::as_u64).map_or(960, |w| w.clamp(320, 1280) as u32);
        let jpeg = tauri::async_runtime::spawn_blocking(move || shot(client.pid, width)).await.map_err(|e| e.to_string())??;
        let state = json!({ "state": inst.state, "placeId": inst.place_id, "note": inst.note });
        return Ok(vec![json!({ "type": "image", "data": base64::engine::general_purpose::STANDARD.encode(jpeg), "mimeType": "image/jpeg" }), text(state.to_string())]);
    }
    if afk::user_idle_ms() < USER_AWAY_MS {
        return Err("The user is using this PC right now. Wait until they have been away for a few seconds, then try again.".to_owned());
    }
    afk::note_user();
    let done = act(app, session, &id, name, args, client).await;
    tokio::time::sleep(SETTLE).await;
    afk::mark_ours();
    done.map(|()| vec![text("Done.")])
}

async fn act(app: &AppHandle, session: &Session, id: &str, name: &str, args: &Map<String, Value>, client: remote_input::Client) -> Result<(), String> {
    let send = |cmd: RemoteCommand| match dispatch::input(app, session.owner, session.owner, RemoteRole::Control, 0, cmd) {
        RemoteEvent::RpcResult { ok: true, .. } => Ok(()),
        RemoteEvent::RpcResult { error, .. } => Err(error.unwrap_or_else(|| "The input didn't go through.".to_owned())),
        _ => Err("The input didn't go through.".to_owned()),
    };
    match name {
        "click" => {
            let (x, y) = (num(args, "x")?.clamp(0.0, 1.0) as f32, num(args, "y")?.clamp(0.0, 1.0) as f32);
            let touch = |what: &str| RemoteCommand::InputTouch { id: id.to_owned(), touch: 0, x, y, what: what.to_owned() };
            send(touch("down"))?;
            tokio::time::sleep(TAP).await;
            send(touch("up"))
        }
        "hold_keys" => {
            let keys = args.get("keys").and_then(Value::as_array).ok_or("Give keys as a list, like [\"W\"].")?;
            let codes: Vec<&str> = keys.iter().map(|k| k.as_str().and_then(move_code).ok_or("Keys can only be W, A, S, D and Space.")).collect::<Result<_, _>>()?;
            let ms = args.get("ms").and_then(Value::as_u64).ok_or("Give ms, how long to hold.")?.clamp(50, 5_000);
            let key = |code: &str, down: bool, repeat: bool| RemoteCommand::InputKey { id: id.to_owned(), code: code.to_owned(), down, repeat };
            let until = Instant::now() + Duration::from_millis(ms);
            let mut held = codes.iter().try_for_each(|c| send(key(c, true, false)));
            while held.is_ok() && Instant::now() < until {
                tokio::time::sleep(KEEP_HELD.min(until.saturating_duration_since(Instant::now()))).await;
                held = codes.iter().try_for_each(|c| send(key(c, true, true)));
            }
            let released = codes.iter().try_for_each(|c| send(key(c, false, false)));
            held.and(released)
        }
        "press_key" => {
            let name = args.get("key").and_then(Value::as_str).unwrap_or_default();
            let scan = scan_of(name).ok_or_else(|| format!("Keys can only be {}.", KEY_NAMES.join(", ")))?;
            let pressed = tauri::async_runtime::spawn_blocking(move || remote_input::tap_key(client, scan)).await.map_err(|e| e.to_string())?;
            if pressed { Ok(()) } else { Err("That client couldn't be brought to the front.".to_owned()) }
        }
        "look" => {
            let (dx, dy) = (num(args, "dx")?.clamp(-1.0, 1.0) as f32, num(args, "dy")?.clamp(-1.0, 1.0) as f32);
            let drag = |x: f32, y: f32, what: &str| RemoteCommand::InputCamera { id: id.to_owned(), x, y, what: what.to_owned() };
            let path = look_path(dx, dy);
            send(drag(path[0].0, path[0].1, "down"))?;
            for &(x, y) in &path[1..] {
                tokio::time::sleep(LOOK_STEP).await;
                send(drag(x, y, "move"))?;
            }
            let (x, y) = path[path.len() - 1];
            send(drag(x, y, "up"))
        }
        _ => Err(format!("There is no tool called {name}.")),
    }
}

fn look_path(dx: f32, dy: f32) -> Vec<(f32, f32)> {
    let (x0, y0) = (0.5 - dx / 2.0, 0.5 - dy / 2.0);
    (0..=LOOK_STEPS).map(|i| i as f32 / LOOK_STEPS as f32).map(|t| (x0 + dx * t, y0 + dy * t)).collect()
}

fn shot(pid: u32, width: u32) -> Result<Vec<u8>, String> {
    let asked = Instant::now();
    loop {
        let preview = window::preview(Some(pid), Some(width), true);
        if preview.hidden {
            return Err("That client is minimized. Call show_window with what \"restore\" first.".to_owned());
        }
        if let Some(shot) = preview.shot.filter(|s| s.at >= asked) {
            return crate::remote::preview::jpeg_of(&shot, JPEG_QUALITY).ok_or_else(|| "The picture couldn't be encoded.".to_owned());
        }
        if asked.elapsed() >= FRESH_SHOT {
            return Err("No picture of that client yet. Live capture may be unavailable on this PC.".to_owned());
        }
        std::thread::sleep(SHOT_POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_scan_codes() {
        assert_eq!(scan_of("E"), Some(0x12));
        assert_eq!(scan_of("9"), Some(0x0A));
        assert_eq!(scan_of("Escape"), None, "Escape opens the leave menu");
        assert_eq!(scan_of("e"), None);
        assert_eq!(move_code("W"), Some("KeyW"));
        assert_eq!(move_code("E"), None);
    }

    #[test]
    fn a_look_drags_through_the_middle_and_stays_inside() {
        for (dx, dy) in [(1.0, 0.0), (-1.0, 1.0), (0.25, -0.5), (0.0, 0.0)] {
            let path = look_path(dx, dy);
            assert_eq!(path.len() as u32, LOOK_STEPS + 1);
            assert!(path.iter().all(|&(x, y)| (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)));
            let (first, last) = (path[0], path[path.len() - 1]);
            assert!((last.0 - first.0 - dx).abs() < 1e-5 && (last.1 - first.1 - dy).abs() < 1e-5);
        }
    }
}

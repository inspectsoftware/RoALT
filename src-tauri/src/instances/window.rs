#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod monitors;
mod placement;
#[cfg(windows)]
mod sizing;
#[cfg(windows)]
mod tiny_clients;
#[cfg(windows)]
mod titles;
mod visibility;

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
pub(super) use linux::{activate_pid, hide};
#[cfg(target_os = "linux")]
pub(crate) use linux::{can_enumerate, linux_foreground_pid, linux_main_window, pid_for_wid, window_bounds};
#[cfg(target_os = "macos")]
pub(super) use mac::{activate_pid, hide};
#[cfg(target_os = "macos")]
pub(crate) use mac::{mac_main_window, window_bounds};
#[cfg(windows)]
use windows::Win32::Foundation::HWND;
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, ShowWindowAsync};

use super::capture::{self, FULL_SIZE};
use super::process;
#[cfg(windows)]
use crate::error::{AppError, Result};

#[cfg(target_os = "linux")]
pub use linux::{default_frame, frame_of, micro, place, recover, retitle, retitled, show, sweep, tile, unhide};
#[cfg(target_os = "macos")]
pub use mac::{default_frame, frame_of, micro, place, recover, retitle, retitled, show, sweep, tile, unhide};
#[cfg(windows)]
pub use monitors::{Stand, maximize, open_on, screens, stand_of};
#[cfg(windows)]
pub use placement::ROBLOX_MIN;
#[cfg(any(not(windows), test))]
pub use placement::grid;
pub use placement::slot_rect;
#[cfg(any(target_os = "macos", test))]
pub use placement::small_size;
#[cfg(windows)]
pub use placement::{micro, place, tile};
#[cfg(windows)]
pub use sizing::{
    client_in_frame, default_frame, drag_style, frame_of, free_resize, restore_frames, set_style, style_of,
};
#[cfg(windows)]
pub use tiny_clients::{sweep, user_sized};
#[cfg(windows)]
pub use titles::{retitle, retitled};
pub use visibility::{cycle, hide_on_launch, show_all};
#[cfg(windows)]
pub use visibility::{recover, show, unhide};

pub struct Thumb {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    Focus,
    Minimize,
    Restore,
}

#[derive(Clone)]
pub struct Shot {
    pub thumb: Arc<Thumb>,
    pub seq: u32,
    pub at: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Live = 0,
    Minimized = 1,
    NoWindow = 2,
    Pending = 3,
    Unsupported = 4,
}

pub fn status_of(minimized: Option<bool>, has_shot: bool, unsupported: bool) -> Status {
    match (minimized, has_shot, unsupported) {
        (None, ..) => Status::NoWindow,
        (Some(true), ..) => Status::Minimized,
        (Some(false), true, _) => Status::Live,
        (Some(false), false, true) => Status::Unsupported,
        (Some(false), false, false) => Status::Pending,
    }
}

pub struct Preview {
    pub status: Status,
    pub hidden: bool,
    pub shot: Option<Shot>,
}

impl Preview {
    pub fn to_bytes(&self, known: u32) -> Vec<u8> {
        let (w, h, seq, age) = self.shot.as_ref().map_or((0, 0, 0, 0), |s| {
            (s.thumb.width, s.thumb.height, s.seq, u32::try_from(s.at.elapsed().as_millis()).unwrap_or(u32::MAX))
        });
        let rgba = self.shot.as_ref().filter(|s| s.seq != known).map_or(&[][..], |s| &s.thumb.rgba);
        let mut b = Vec::with_capacity(24 + rgba.len());
        for v in [w, h, self.status as u32, u32::from(self.hidden), seq, age] {
            b.extend(v.to_le_bytes());
        }
        b.extend_from_slice(rgba);
        b
    }
}

pub fn preview(pid: Option<u32>, max_w: Option<u32>, remote: bool) -> Preview {
    let Some((hwnd, iconic)) = pid.and_then(process::main_window) else {
        return Preview { status: status_of(None, false, false), hidden: false, shot: None };
    };
    if !iconic && let Some(max_w) = max_w {
        super::capture::request(hwnd, max_w, remote);
    }
    let shot = super::capture::last(hwnd, max_w, remote);
    Preview {
        status: status_of(Some(iconic), shot.is_some(), super::capture::unsupported(hwnd, remote)),
        hidden: iconic,
        shot,
    }
}

pub fn screenshot(pid: u32, wait: Duration) -> Option<Shot> {
    let asked = Instant::now();
    loop {
        let (hwnd, iconic) = process::main_window(pid)?;
        if iconic {
            return None;
        }
        capture::request(hwnd, FULL_SIZE, true);
        if let Some(shot) = capture::last(hwnd, Some(FULL_SIZE), true).filter(|s| s.at >= asked) {
            return Some(shot);
        }
        if asked.elapsed() >= wait {
            return None;
        }
        std::thread::sleep(SCREENSHOT_POLL);
    }
}
const RESTORE_TRIES: u32 = 3;
const RESTORE_GAP: Duration = Duration::from_millis(30);
const RESTORE_WAITS: u32 = 66;
const SCREENSHOT_POLL: Duration = Duration::from_millis(50);

#[cfg(windows)]
struct TinyClient {
    pid: u32,
    size: (u32, u32),
}
const RESIZE_WAITS: u32 = 100;
const RESIZE_GAP: Duration = Duration::from_millis(20);
pub(super) const UNHIDE_TIME: Duration =
    RESTORE_GAP.saturating_mul(RESTORE_TRIES + RESTORE_WAITS).saturating_add(RESIZE_GAP.saturating_mul(RESIZE_WAITS));
#[cfg(windows)]
const MIN_CLIENT_SIZE: u32 = 16;

#[cfg(windows)]
pub(super) fn hide(hwnd: HWND) {
    let _ = unsafe { ShowWindowAsync(hwnd, SW_SHOWMINNOACTIVE) };
}

#[cfg(windows)]
fn un_iconify(hwnd: HWND) {
    for n in 0..RESTORE_TRIES + RESTORE_WAITS {
        unsafe {
            if !IsIconic(hwnd).as_bool() {
                return;
            }
            if n < RESTORE_TRIES {
                let _ = ShowWindowAsync(hwnd, SW_SHOWNOACTIVATE);
            }
        }
        std::thread::sleep(RESTORE_GAP);
    }
}

#[cfg(windows)]
fn window_to_change(pid: u32) -> Result<HWND> {
    let (hwnd, _) =
        process::main_window(pid).ok_or_else(|| AppError::Invalid(tr!("That client has no window yet.")))?;
    if process::hung(pid) {
        return Err(AppError::Invalid(tr!("That client isn't responding.")));
    }
    Ok(hwnd)
}

pub type Rect = (i32, i32, i32, i32);
pub type Small = Option<(u32, u32)>;

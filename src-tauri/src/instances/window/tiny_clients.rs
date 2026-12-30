use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::{LazyLock, MutexGuard};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsIconic, IsZoomed};

use super::sizing::{client_size, frame_or_default, free_resize};
use super::{MIN_CLIENT_SIZE, TinyClient};
use crate::instances::process;

const MOST_FIXING: usize = 4;

static TINY: Mutex<Vec<TinyClient>> = Mutex::new(Vec::new());

pub(super) static TINY_TRIED: LazyLock<Mutex<HashMap<u32, Instant>>> = LazyLock::new(Mutex::default);
pub(super) const TINY_RETRY: Duration = Duration::from_secs(60);
static TINY_FIXING: Mutex<Vec<isize>> = Mutex::new(Vec::new());

fn sane_client_size((w, h): (u32, u32)) -> bool {
    w >= MIN_CLIENT_SIZE && h >= MIN_CLIENT_SIZE
}

pub(super) fn size_set_now(pid: u32) {
    TINY_TRIED.lock().unwrap_or_else(|e| e.into_inner()).insert(pid, Instant::now());
}

pub(super) fn tiny() -> MutexGuard<'static, Vec<TinyClient>> {
    TINY.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn set_tiny(pid: u32, size: Option<(u32, u32)>) {
    size_set_now(pid);
    let mut t = tiny();
    t.retain(|e| e.pid != pid);
    if let Some(size) = size.filter(|&s| sane_client_size(s)) {
        t.push(TinyClient { pid, size });
    }
}

pub fn user_sized(pid: u32, hwnd: HWND) {
    if unsafe { IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() } {
        return;
    }
    if let Some(size) = client_size(hwnd).filter(|&s| sane_client_size(s))
        && let Some(e) = tiny().iter_mut().find(|e| e.pid == pid)
    {
        e.size = size;
    }
}

pub(super) fn back_to_tiny(pid: u32, hwnd: HWND) {
    let Some(size) = tiny().iter().find(|e| e.pid == pid).map(|e| e.size).filter(|&s| sane_client_size(s)) else {
        return;
    };
    if unsafe { IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() } || client_size(hwnd) == Some(size) {
        return;
    }
    size_set_now(pid);
    let (fw, fh) = frame_or_default(hwnd);
    free_resize(hwnd, (0, 0, size.0 as i32 + fw, size.1 as i32 + fh), true);
}

fn keep_tiny(pid: u32, hwnd: HWND, recent: bool) {
    let Some(size) = tiny().iter().find(|e| e.pid == pid).map(|e| e.size).filter(|&s| sane_client_size(s)) else {
        return;
    };
    let h = hwnd.0 as isize;
    if recent
        || client_size(hwnd) == Some(size)
        || unsafe { GetForegroundWindow() == hwnd || IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() }
        || process::hung(pid)
    {
        return;
    }
    {
        let mut fixing = TINY_FIXING.lock().unwrap_or_else(|e| e.into_inner());
        if fixing.contains(&h) || fixing.len() >= MOST_FIXING {
            return;
        }
        fixing.push(h);
    }
    log::info!("client {pid}: tiny but {:?}: putting it back to {size:?}", client_size(hwnd));
    std::thread::spawn(move || {
        let hwnd = HWND(h as *mut _);
        back_to_tiny(pid, hwnd);
        if !unsafe { IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() }
            && let Some(now) = client_size(hwnd).filter(|&now| sane_client_size(now) && now != size)
            && let Some(e) = tiny().iter_mut().find(|e| e.pid == pid && e.size == size)
        {
            log::info!("client {pid}: stays at {now:?}, not {size:?}");
            e.size = now;
        }
        TINY_FIXING.lock().unwrap_or_else(|e| e.into_inner()).retain(|f| *f != h);
    });
}

pub fn sweep(clients: &[(u32, Option<(u32, u32)>)], borderless: bool) {
    {
        let recent: Vec<u32> = TINY_TRIED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|(_, at)| at.elapsed() < TINY_RETRY)
            .map(|(p, _)| *p)
            .collect();
        let mut t = tiny();
        t.retain(|e| clients.iter().any(|c| c.0 == e.pid && (c.1.is_some() || recent.contains(&e.pid))));
        for &(pid, size) in clients {
            if let Some(size) = size
                && !recent.contains(&pid)
                && !t.iter().any(|e| e.pid == pid)
            {
                t.push(TinyClient { pid, size });
            }
        }
        drop(t);
        TINY_TRIED.lock().unwrap_or_else(|e| e.into_inner()).retain(|pid, _| clients.iter().any(|c| c.0 == *pid));
        for &(pid, _) in clients {
            if let Some((hwnd, minimized)) = process::main_window(pid) {
                super::sizing::FRAMES.sync(hwnd, borderless);
                if !minimized {
                    keep_tiny(pid, hwnd, recent.contains(&pid));
                }
            }
        }
    }
}

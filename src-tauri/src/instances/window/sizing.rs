use std::sync::Mutex;

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetClientRect, GetWindowLongPtrW, GetWindowRect, IsIconic, IsZoomed, SW_SHOWNOACTIVATE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
    ShowWindowAsync, WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_SYSMENU,
    WS_THICKFRAME,
};

use super::{MIN_CLIENT_SIZE, RESIZE_GAP, RESIZE_WAITS, RESTORE_GAP, RESTORE_WAITS, un_iconify};
use crate::instances::process;

static RESIZING: Mutex<Vec<isize>> = Mutex::new(Vec::new());

fn borderless(style: u32) -> u32 {
    (style & !(WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX).0) | WS_POPUP.0
}

pub fn drag_style(style: u32) -> u32 {
    (style & !WS_THICKFRAME.0) | WS_POPUP.0
}

pub fn style_of(hwnd: HWND) -> isize {
    unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) }
}

pub fn set_style(hwnd: HWND, style: isize) {
    unsafe { SetWindowLongPtrW(hwnd, GWL_STYLE, style) };
}

// Serialize shutdown with the tracker so a queued sweep cannot hide the frames again.
#[derive(Default)]
pub(super) struct WindowFrames {
    exiting: Mutex<bool>,
}

pub(super) static FRAMES: WindowFrames = WindowFrames { exiting: Mutex::new(false) };

impl WindowFrames {
    pub(super) fn sync(&self, hwnd: HWND, enabled: bool) {
        let exiting = self.exiting.lock().unwrap_or_else(|e| e.into_inner());
        if !*exiting {
            sync_frame(hwnd, enabled);
        }
    }

    pub(super) fn restore(&self, windows: impl IntoIterator<Item = HWND>) {
        *self.exiting.lock().unwrap_or_else(|e| e.into_inner()) = true;
        for hwnd in windows {
            sync_frame(hwnd, false);
        }
    }
}

pub fn restore_frames(pids: impl Iterator<Item = u32>) {
    FRAMES.restore(pids.filter_map(|pid| process::main_window(pid).map(|(hwnd, _)| hwnd)));
}

fn sync_frame(hwnd: HWND, enabled: bool) {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::WindowsAndMessaging::{GetPropW, RemovePropW, SWP_ASYNCWINDOWPOS, SetPropW};
    use windows::core::w;

    // Keep only the bits we removed, tied to the window's lifetime even across RoALT restarts.
    let key = w!("RoALT.Frame");
    let mask = (WS_CAPTION | WS_THICKFRAME).0;
    let saved = unsafe { GetPropW(hwnd, key) }.0 as u32 & mask;
    if !enabled && saved == 0 {
        return;
    }
    let style = style_of(hwnd) as u32;
    if style == 0 || style & WS_POPUP.0 != 0 {
        return;
    }
    let next = if enabled { style & !mask } else { style | saved };
    if next != style {
        if enabled && saved == 0 {
            let bits = HANDLE((style & mask) as usize as *mut _);
            if unsafe { SetPropW(hwnd, key, Some(bits)) }.is_err() {
                return;
            }
        }
        set_style(hwnd, next as isize);
        if style_of(hwnd) as u32 & mask != next & mask {
            return;
        }
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_ASYNCWINDOWPOS;
        let _ = unsafe { SetWindowPos(hwnd, None, 0, 0, 0, 0, flags) };
    }
    if !enabled {
        let _ = unsafe { RemovePropW(hwnd, key) };
    }
}

pub fn free_resize(hwnd: HWND, (x, y, w, h): (i32, i32, i32, i32), keep_place: bool) {
    crate::instances::resize::mark_small(hwnd);
    let id = hwnd.0 as isize;
    let mut ours = false;
    for _ in 0..RESIZE_WAITS {
        {
            let mut busy = RESIZING.lock().unwrap_or_else(|e| e.into_inner());
            if !busy.contains(&id) {
                busy.push(id);
                ours = true;
                break;
            }
        }
        std::thread::sleep(RESIZE_GAP);
    }
    if !ours {
        log::debug!("resize skipped: another resize of that window is still going");
        return;
    }
    let w = w.max(MIN_CLIENT_SIZE as i32);
    let h = h.max(MIN_CLIENT_SIZE as i32);
    if !unsafe { IsIconic(hwnd).as_bool() } {
        let style = style_of(hwnd);
        set_style(hwnd, borderless(style as u32) as isize);
        let place = if keep_place { SWP_NOMOVE } else { Default::default() };
        if let Err(e) = unsafe { SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE | place) } {
            log::debug!("resize failed: {e}");
        }
        set_style(hwnd, style);
        let _ = unsafe {
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )
        };
    }
    RESIZING.lock().unwrap_or_else(|e| e.into_inner()).retain(|b| *b != id);
}

pub fn frame_of(pid: u32) -> Option<(i32, i32)> {
    process::main_window(pid).filter(|w| !w.1).and_then(|(hwnd, _)| frame(hwnd))
}

pub fn default_frame() -> (i32, i32) {
    use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem};
    use windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE;
    let mut r = RECT::default();
    match unsafe { AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, false, WINDOW_EX_STYLE(0), GetDpiForSystem()) }
    {
        Ok(()) => (r.right - r.left, r.bottom - r.top),
        Err(_) => (16, 39),
    }
}

pub(super) fn normal(hwnd: HWND) {
    if unsafe { IsIconic(hwnd).as_bool() } {
        un_iconify(hwnd);
    }
    if unsafe { IsZoomed(hwnd).as_bool() } {
        let _ = unsafe { ShowWindowAsync(hwnd, SW_SHOWNOACTIVATE) };
        for _ in 0..RESTORE_WAITS {
            if !unsafe { IsZoomed(hwnd).as_bool() } {
                return;
            }
            std::thread::sleep(RESTORE_GAP);
        }
    }
}

pub(super) fn frame(hwnd: HWND) -> Option<(i32, i32)> {
    if unsafe { IsIconic(hwnd).as_bool() } {
        return None;
    }
    let (mut w, mut c) = (RECT::default(), RECT::default());
    unsafe {
        GetWindowRect(hwnd, &mut w).ok()?;
        GetClientRect(hwnd, &mut c).ok()?;
    }
    if c.right <= 0 || c.bottom <= 0 {
        return None;
    }
    let (fw, fh) = (w.right - w.left - c.right, w.bottom - w.top - c.bottom);
    ((0..=128).contains(&fw) && (0..=128).contains(&fh)).then_some((fw, fh))
}

pub(super) fn frame_or_default(hwnd: HWND) -> (i32, i32) {
    frame(hwnd).unwrap_or_else(|| if (style_of(hwnd) as u32) & WS_CAPTION.0 != 0 { default_frame() } else { (0, 0) })
}

pub fn client_in_frame(hwnd: HWND) -> Option<(RECT, RECT)> {
    let (mut client, mut frame, mut origin) = (RECT::default(), RECT::default(), POINT::default());
    unsafe {
        if IsIconic(hwnd).as_bool() {
            return None;
        }
        GetClientRect(hwnd, &mut client).ok()?;
        ClientToScreen(hwnd, &mut origin).ok().ok()?;
        DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut frame).cast(), size_of::<RECT>() as u32)
            .ok()?;
    }
    let client =
        RECT { left: origin.x, top: origin.y, right: origin.x + client.right, bottom: origin.y + client.bottom };
    (client.right > client.left && client.bottom > client.top).then_some((client, frame))
}

pub(super) fn client_size(hwnd: HWND) -> Option<(u32, u32)> {
    let mut r = RECT::default();
    unsafe { GetClientRect(hwnd, &mut r) }.ok()?;
    Some(((r.right - r.left).max(0) as u32, (r.bottom - r.top).max(0) as u32))
}

#[cfg(windows)]
use super::monitors::{monitor_rects, move_into, stand};
#[cfg(windows)]
use super::placement::restore_cmd;
#[cfg(windows)]
use super::sizing::frame;
#[cfg(windows)]
use super::tiny_clients::{TINY_RETRY, TINY_TRIED, set_tiny, tiny};
#[cfg(windows)]
use super::visibility::back_from_park;
use super::visibility::{all_at_once, next_in_cycle};
use super::*;
#[cfg(windows)]
use windows::Win32::Foundation::{LPARAM, RECT, WPARAM};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowPos, WS_OVERLAPPEDWINDOW,
};

#[cfg(windows)]
#[test]
fn borderless_windows_restore_the_original_frame_without_moving() {
    use super::sizing::WindowFrames;
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_THICKFRAME};
    use windows::core::w;

    unsafe {
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("test"),
            WS_OVERLAPPEDWINDOW,
            40,
            50,
            640,
            480,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let frames = WindowFrames::default();
        let original = style_of(hwnd);
        let mut before = RECT::default();
        GetWindowRect(hwnd, &mut before).unwrap();
        let framed = frame(hwnd).unwrap();
        assert!(framed.1 > 0);
        frames.sync(hwnd, true);
        frames.sync(hwnd, true);
        assert_eq!(frame(hwnd), Some((0, 0)));
        frames.sync(hwnd, false);
        assert_eq!(style_of(hwnd), original);
        assert_eq!(frame(hwnd), Some(framed));
        let mut after = RECT::default();
        GetWindowRect(hwnd, &mut after).unwrap();
        assert_eq!(before, after);
        let fixed = original & !(WS_THICKFRAME.0 as isize);
        set_style(hwnd, fixed);
        frames.sync(hwnd, true);
        frames.restore([hwnd]);
        assert_eq!(style_of(hwnd), fixed);
        frames.sync(hwnd, true);
        assert_eq!(style_of(hwnd), fixed, "a late sweep must not undo exit cleanup");
        DestroyWindow(hwnd).unwrap();
    }
}

#[cfg(windows)]
#[test]
fn a_new_window_moves_into_the_area_and_keeps_its_size_or_fullscreen() {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;
    unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> windows::Win32::Foundation::LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    let rect = |hwnd| {
        let mut r = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut r) }.unwrap();
        (r.left, r.top, r.right - r.left, r.bottom - r.top)
    };
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(plain),
            lpszClassName: w!("roalt-test-move"),
            ..Default::default()
        });
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("roalt-test-move"),
            w!("t"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            800,
            600,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        move_into(hwnd, (50, 60, 400, 300));
        assert_eq!(rect(hwnd), (50, 60, 400, 300), "too big: cut to the area");
        move_into(hwnd, (50, 60, 700, 650));
        assert_eq!(rect(hwnd), (200, 235, 400, 300), "fits: same size, centered");
        assert!(matches!(stand(hwnd), Some(Stand::Normal((200, 235, 400, 300), Some(_)))));
        let (screen, _) = monitor_rects(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)).unwrap();
        SetWindowPos(hwnd, None, screen.0, screen.1, screen.2, screen.3, SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
        assert_eq!(stand(hwnd), None, "fullscreen");
        move_into(hwnd, (50, 60, 700, 650));
        assert_eq!(rect(hwnd), (50, 60, 700, 650), "fullscreen: fills where it goes");
        DestroyWindow(hwnd).unwrap();
    }
}

#[test]
fn next_in_cycle_wraps_and_starts_at_an_end() {
    let order = [10, 20, 30];
    assert_eq!(next_in_cycle(&order, Some(20), true), Some(30));
    assert_eq!(next_in_cycle(&order, Some(30), true), Some(10));
    assert_eq!(next_in_cycle(&order, Some(10), false), Some(30));
    assert_eq!(next_in_cycle(&order, Some(20), false), Some(10));
    assert_eq!(next_in_cycle(&order, Some(99), true), Some(10));
    assert_eq!(next_in_cycle(&order, None, false), Some(30));
    assert_eq!(next_in_cycle(&[], Some(10), true), None);
    assert_eq!(next_in_cycle(&[], None, false), None);
    assert_eq!(next_in_cycle(&[7], Some(7), true), Some(7));
    assert_eq!(next_in_cycle(&[7], Some(7), false), Some(7));
}

#[cfg(windows)]
unsafe extern "system" fn insists(
    hwnd: HWND,
    msg: u32,
    w: windows::Win32::Foundation::WPARAM,
    l: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, MINMAXINFO, WM_GETMINMAXINFO};
    if msg == WM_GETMINMAXINFO {
        unsafe { (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = windows::Win32::Foundation::POINT { x: 800, y: 600 } };
        return windows::Win32::Foundation::LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

#[cfg(windows)]
fn moved_size(toggle: bool, size_loop: bool, start: (i32, i32)) -> (i32, i32) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, PostMessageW, RegisterClassW, SC_MOVE, SC_SIZE, SendMessageW, WINDOW_EX_STYLE,
        WM_KEYDOWN, WM_SYSCOMMAND, WNDCLASSW, WS_VISIBLE,
    };
    use windows::core::w;
    unsafe {
        let class =
            WNDCLASSW { lpfnWndProc: Some(insists), lpszClassName: w!("roalt-test-moveloop"), ..Default::default() };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("roalt-test-moveloop"),
            w!("t"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            100,
            100,
            1000,
            800,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        free_resize(hwnd, (100, 100, start.0, start.1), false);
        let h = hwnd.0 as isize;
        let keys = std::thread::spawn(move || {
            let hwnd = HWND(h as *mut _);
            std::thread::sleep(std::time::Duration::from_millis(400));
            if toggle {
                set_style(hwnd, drag_style(style_of(hwnd) as u32) as isize);
            }
            let _ = PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(0x27), LPARAM(0));
            for _ in 0..5 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                let _ = PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(if size_loop { 0x25 } else { 0x27 }), LPARAM(0));
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
            let _ = PostMessageW(Some(hwnd), WM_KEYDOWN, WPARAM(0x0D), LPARAM(0));
        });
        SendMessageW(
            hwnd,
            WM_SYSCOMMAND,
            Some(WPARAM(if size_loop { SC_SIZE } else { SC_MOVE } as usize)),
            Some(LPARAM(0)),
        );
        keys.join().unwrap();
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r).unwrap();
        let size = (r.right - r.left, r.bottom - r.top);
        let moved = r.left != 100;
        DestroyWindow(hwnd).unwrap();
        println!("toggle {toggle} size_loop {size_loop}: size {size:?}, moved {moved}");
        size
    }
}

#[cfg(windows)]
#[test]
fn a_size_just_set_is_left_alone() {
    const PID: u32 = 4_000_000_001;
    set_tiny(PID, None);
    let recent = TINY_TRIED.lock().unwrap().get(&PID).is_some_and(|t| t.elapsed() < TINY_RETRY);
    assert!(recent, "normal size or a big tile isn't undone by a sweep with an older list");
    TINY_TRIED.lock().unwrap().remove(&PID);
}

#[cfg(windows)]
#[test]
#[ignore = "opens a window: run on a desktop of its own"]
fn move_loop_keeps_the_size_with_the_drag_style() {
    println!("without: {:?}", moved_size(false, false, (200, 150)));
    assert_eq!(moved_size(true, false, (200, 150)), (200, 150));
}

#[cfg(windows)]
#[test]
#[ignore = "opens a window: run on a desktop of its own"]
fn size_loop_goes_below_the_minimum_with_the_drag_style() {
    println!("small, plain: {:?}", moved_size(false, true, (500, 400)));
    println!("small, drag style: {:?}", moved_size(true, true, (500, 400)));
    println!("big, plain: {:?}", moved_size(false, true, (900, 700)));
    println!("big, drag style: {:?}", moved_size(true, true, (900, 700)));
}

#[cfg(windows)]
#[test]
fn goes_below_the_windows_minimum_and_keeps_its_frame() {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW,
    };
    use windows::core::w;
    unsafe {
        let class =
            WNDCLASSW { lpfnWndProc: Some(insists), lpszClassName: w!("roalt-test-minsize"), ..Default::default() };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("roalt-test-minsize"),
            w!("t"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            1000,
            800,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let before = style_of(hwnd);

        SetWindowPos(hwnd, None, 0, 0, 200, 150, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r).unwrap();
        assert_eq!(r.right - r.left, 800, "with a frame, Windows holds it to the minimum");

        free_resize(hwnd, (0, 0, 200, 150), true);
        GetWindowRect(hwnd, &mut r).unwrap();
        assert_eq!((r.right - r.left, r.bottom - r.top), (200, 150));
        assert_eq!(style_of(hwnd), before, "title bar and edges are back");
        assert!(frame(hwnd).unwrap().0 > 0, "and drawn");

        SetWindowPos(hwnd, None, 50, 50, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
        GetWindowRect(hwnd, &mut r).unwrap();
        assert_eq!((r.right - r.left, r.bottom - r.top), (200, 150));
        DestroyWindow(hwnd).unwrap();
    }
}

#[test]
fn one_slow_item_holds_up_only_itself() {
    use std::sync::atomic::{AtomicU32, Ordering};
    static DONE: AtomicU32 = AtomicU32::new(0);
    let slow = |ms: u64| {
        std::thread::sleep(Duration::from_millis(ms));
        DONE.fetch_add(1, Ordering::SeqCst);
    };
    let at = Instant::now();
    assert!(!all_at_once(vec![1500, 0, 0, 0], Duration::from_millis(400), slow), "not all in time");
    assert!(at.elapsed() < Duration::from_millis(1000), "the wait has a limit");
    assert_eq!(DONE.load(Ordering::SeqCst), 3, "the others are done");
    assert!(all_at_once(vec![0, 0], Duration::from_secs(5), slow));
    assert!(all_at_once(Vec::<u64>::new(), Duration::ZERO, slow), "nothing to do");
}

#[cfg(windows)]
#[test]
fn a_parked_window_comes_back_the_same_size() {
    let r = back_from_park(RECT { left: -30_000, top: 40, right: -29_200, bottom: 640 });
    assert_eq!((r.left, r.top, r.right, r.bottom), (100, 100, 900, 700));
}

#[cfg(windows)]
#[test]
fn the_sweep_keeps_a_tiny_size_of_its_own_and_forgets_the_rest() {
    set_tiny(4_000_001, Some((100, 80)));
    sweep(&[(4_000_001, Some((320, 240))), (4_000_002, Some((320, 240))), (4_000_003, None)], false);
    let of = |pid| tiny().iter().find(|e| e.pid == pid).map(|e| e.size);
    assert_eq!(of(4_000_001), Some((100, 80)), "the size it was made tiny at");
    assert_eq!(of(4_000_002), Some((320, 240)), "from before RoALT restarted");
    tiny().iter_mut().find(|e| e.pid == 4_000_001).unwrap().size = (500, 400);
    sweep(&[(4_000_001, Some((320, 240))), (4_000_002, Some((320, 240)))], false);
    assert_eq!(of(4_000_001), Some((500, 400)), "a size the user dragged it to stays too");
    assert_eq!(of(4_000_003), None);
    sweep(&[(4_000_001, None)], false);
    assert_eq!(of(4_000_001), Some((500, 400)), "just set: kept for the tracker to catch up");
    TINY_TRIED.lock().unwrap().remove(&4_000_001);
    sweep(&[(4_000_001, None)], false);
    assert_eq!(of(4_000_001), None, "back to normal");
    assert_eq!(of(4_000_002), None, "gone");
}

#[test]
fn says_why_there_is_no_live_picture() {
    assert_eq!(status_of(None, false, true), Status::NoWindow);
    assert_eq!(
        status_of(Some(true), true, false),
        Status::Minimized,
        "only a real minimize says so, old picture or not"
    );
    assert_eq!(status_of(Some(true), false, true), Status::Minimized);
    assert_eq!(status_of(Some(false), true, true), Status::Live);
    assert_eq!(status_of(Some(false), false, false), Status::Pending, "a first frame or a timeout isn't minimized");
    assert_eq!(status_of(Some(false), false, true), Status::Unsupported);
}

#[test]
fn sends_the_pixels_only_of_a_new_picture() {
    let at = Instant::now().checked_sub(std::time::Duration::from_secs(2)).unwrap();
    let shot = Shot { thumb: Arc::new(Thumb { width: 1, height: 2, rgba: vec![9; 8] }), seq: 7, at };
    let p = Preview { status: Status::Minimized, hidden: true, shot: Some(shot) };
    let word = |b: &[u8], i: usize| u32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap());

    let new = p.to_bytes(6);
    assert_eq!(new.len(), 24 + 8);
    assert_eq!((word(&new, 0), word(&new, 1), word(&new, 2), word(&new, 3), word(&new, 4)), (1, 2, 1, 1, 7));
    assert!(word(&new, 5) >= 2000, "the age");
    assert_eq!(&new[24..], [9; 8]);

    assert_eq!(p.to_bytes(7).len(), 24, "known: the header alone");
    let none = Preview { status: Status::NoWindow, hidden: false, shot: None }.to_bytes(0);
    assert_eq!(none.len(), 24);
    assert_eq!(word(&none, 2), 2);
}

#[test]
fn layout_slots() {
    use crate::model::WindowLayout::*;
    let (area, frame, micro) = ((0, 0, 1920, 1040), (16, 39), (320, 240));
    assert_eq!(slot_rect(Off, 0, 4, area, frame, micro), None);
    let tiny = |slot, n| slot_rect(Tiny, slot, n, area, frame, micro).unwrap();
    assert_eq!(tiny(3, 4), tiny(3, 50));
    assert_eq!(tiny(3, 4), ((3 * 336, 0, 336, 279), Some(micro)));
    assert_eq!(tiny(15, 20).0, tiny(0, 20).0);
    for n in [1, 2, 6, 13] {
        for slot in 0..n {
            assert_eq!(slot_rect(Fit, slot, n, area, frame, micro).unwrap().0, grid(n, area, None)[slot]);
        }
    }
    assert_eq!(slot_rect(Fit, 0, 1, area, frame, micro).unwrap().1, None);
    assert_eq!(slot_rect(Fit, 0, 4, area, frame, micro).unwrap().1, Some((960 - 16, 520 - 39)));
    assert!(slot_rect(Fit, 5, 2, area, frame, micro).is_some());
    assert_eq!(small_size((816 + 16, 638 + 39), frame), None);
    assert_eq!(small_size((815 + 16, 638 + 39), frame), Some((815, 638)));
    assert_eq!(small_size((816 + 16, 637 + 39), frame), Some((816, 637)));
}

#[test]
fn grids_fit_the_work_area() {
    let area = (0, 40, 1920, 1000);
    assert_eq!(grid(0, area, None), []);
    assert_eq!(grid(1, area, None), [(0, 40, 1920, 1000)]);
    assert_eq!(grid(2, area, None), [(0, 40, 960, 1000), (960, 40, 960, 1000)]);
    assert_eq!(grid(4, area, None)[3], (960, 540, 960, 500), "2 x 2");
    assert!(grid(12, area, None).iter().all(|&(x, y, w, h)| x >= 0 && x + w <= 1920 && y >= 40 && y + h <= 1040));
    let micro = grid(16, area, Some((336, 279)));
    assert_eq!(micro[4], (1344, 40, 336, 279));
    assert_eq!(micro[5], (0, 319, 336, 279));
    assert_eq!(micro[15], (0, 40, 336, 279));
    assert_eq!(grid(2, (0, 0, 100, 100), Some((300, 300))), [(0, 0, 300, 300), (0, 0, 300, 300)]);
}

#[cfg(windows)]
#[test]
fn placements_come_back_without_the_focus() {
    let (min, max, normal) = (SW_SHOWMINIMIZED.0 as u32, SW_SHOWMAXIMIZED.0 as u32, 1);
    let quiet = SW_SHOWNOACTIVATE.0 as u32;
    assert_eq!(restore_cmd(max, false), max);
    assert_eq!(restore_cmd(min, true), max);
    assert_eq!(restore_cmd(min, false), quiet);
    assert_eq!(restore_cmd(normal, false), quiet);
}

#[cfg(windows)]
#[test]
fn collapsed_tiny_sizes_are_rejected() {
    const PID: u32 = 4_000_000_099;
    for bad in [(0, 0), (1, 240), (240, 1), (15, 15)] {
        set_tiny(PID, Some(bad));
        assert!(!tiny().iter().any(|e| e.pid == PID), "{bad:?} must not be stored");
    }
    set_tiny(PID, Some((320, 240)));
    assert_eq!(tiny().iter().find(|e| e.pid == PID).map(|e| e.size), Some((320, 240)));
    set_tiny(PID, None);
    TINY_TRIED.lock().unwrap().remove(&PID);
}

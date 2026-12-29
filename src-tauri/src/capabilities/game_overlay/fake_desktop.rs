//! A desktop whose foreground, keys, cursor and time are made up, for tests of
//! the panels on stand-in game windows far outside the screen. The real mouse
//! is never touched.

use super::finder::Desktop;
use super::geometry::Rect;
use super::mover::Keys;
use parking_lot::Mutex;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetForegroundWindow, GetWindowThreadProcessId, RegisterClassW,
    WINDOW_EX_STYLE, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    WS_VISIBLE,
};

/// The interface language and the known panels are one for the whole program.
pub(crate) static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Nothing any test does may take the focus. Which other window has it is up to
/// the people who use this computer meanwhile.
pub(crate) fn assert_focus_is_elsewhere() {
    let mut owner = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut owner)) };
    assert_ne!(owner, std::process::id(), "a test window took the focus");
}

pub(crate) const CTRL_ALT: Keys = Keys {
    ctrl: true,
    alt: true,
    shift: false,
};

pub(crate) struct World {
    pub clock: Cell<u64>,
    pub front: Cell<HWND>,
    pub hub: HWND,
    pub games: RefCell<Vec<HWND>>,
    /// Made-up processes by window; all others belong to none.
    pub processes: RefCell<HashMap<isize, u32>>,
    pub keys: Cell<Keys>,
    pub cursor: Cell<(i32, i32)>,
}

pub(crate) struct FakeDesktop(pub Rc<World>);

impl Desktop for FakeDesktop {
    fn clock(&self) -> u64 {
        self.0.clock.get()
    }
    fn foreground(&self) -> HWND {
        self.0.front.get()
    }
    fn is_game(&mut self, hwnd: HWND) -> bool {
        self.0.games.borrow().contains(&hwnd)
    }
    fn is_own(&self, hwnd: HWND) -> bool {
        self.0.hub == hwnd
    }
    fn process(&self, hwnd: HWND) -> u32 {
        let known = self.0.processes.borrow();
        known.get(&(hwnd.0 as isize)).copied().unwrap_or(0)
    }
    fn keys(&self) -> Keys {
        self.0.keys.get()
    }
    fn cursor(&self) -> (i32, i32) {
        self.0.cursor.get()
    }
    fn event_cursor(&self) -> (i32, i32) {
        self.0.cursor.get()
    }
    fn executable(&mut self, _: HWND) -> String {
        "other.exe".to_string()
    }
}

unsafe extern "system" fn plain(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, message, w, l)
}

pub(crate) fn create_window(title: &str, left: i32, top: i32, width: i32, height: i32) -> HWND {
    let place = Rect {
        left,
        top,
        width,
        height,
    };
    create(title, place, WINDOW_EX_STYLE(0))
}

/// Above all others. While somebody types in another program, Windows ignores
/// that a window is to become top-most; one that is created so always is.
pub(crate) fn create_window_on_top(title: &str, place: Rect) -> HWND {
    create(title, place, WS_EX_TOPMOST)
}

fn create(title: &str, place: Rect, style: WINDOW_EX_STYLE) -> HWND {
    let class = w!("D2RHubTestGame");
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(plain),
            lpszClassName: class,
            ..Default::default()
        });
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | style,
            class,
            &HSTRING::from(title),
            WS_POPUP | WS_VISIBLE,
            place.left,
            place.top,
            place.width,
            place.height,
            None,
            None,
            None,
            None,
        )
        .unwrap()
    }
}

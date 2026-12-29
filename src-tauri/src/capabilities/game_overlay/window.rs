//! Win32 helpers for windows that float over the game without taking focus.

use super::geometry::Rect;
use super::paint::{self, Bitmap};
use std::collections::HashMap;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HINSTANCE, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, EnumWindows, GetClientRect, GetCursorPos, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, RegisterClassW, SetWindowLongPtrW,
    SetWindowPos, SetWindowTextW, ShowWindow, GWL_EXSTYLE, HWND_TOPMOST, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, WNDCLASSW, WNDPROC, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const PROCESS_NAME_TTL_MS: u64 = 1_000;
/// How often a panel looks whether the game has come to lie above it.
const ABOVE_INTERVAL_MS: u64 = 500;

/// Panels that can be moved with the mouse, on whichever thread they live.
static MOVABLE: parking_lot::Mutex<Vec<isize>> = parking_lot::Mutex::new(Vec::new());

/// Of several panels under the mouse only the uppermost may answer it.
pub(crate) struct MovablePanel(HWND);

impl MovablePanel {
    pub(crate) fn new(hwnd: HWND) -> Self {
        MOVABLE.lock().push(hwnd.0 as isize);
        Self(hwnd)
    }

    pub(crate) fn is_uppermost_at(&self, point: (i32, i32)) -> bool {
        let others: Vec<isize> = {
            let known = MOVABLE.lock();
            let own = self.0 .0 as isize;
            known.iter().copied().filter(|it| *it != own).collect()
        };
        let there = |hwnd: isize| {
            let hwnd = HWND(hwnd as *mut _);
            unsafe { IsWindowVisible(hwnd) }.as_bool()
                && window_rect(hwnd).is_some_and(|rect| rect.contains(point))
        };
        let others: Vec<isize> = others.into_iter().filter(|hwnd| there(*hwnd)).collect();
        others.is_empty()
            || !windows_above(self.0)
                .iter()
                .any(|above| others.contains(&(above.0 as isize)))
    }
}

impl Drop for MovablePanel {
    fn drop(&mut self) {
        let own = self.0 .0 as isize;
        MOVABLE.lock().retain(|it| *it != own);
    }
}

/// A top-most window that never takes focus and is painted as a whole.
pub(crate) struct Layer {
    pub hwnd: HWND,
    pub shown: Option<Rect>,
    click_through: bool,
    looked_above_at: Option<u64>,
}

impl Layer {
    pub(crate) fn create(
        class: PCWSTR,
        procedure: WNDPROC,
        click_through: bool,
    ) -> Result<Self, String> {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetModuleHandleW(name: *const u16) -> isize;
        }
        let mut style = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        if click_through {
            style |= WS_EX_TRANSPARENT;
        }
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(std::ptr::null()) as *mut _);
            // Registration outlives the thread, so a restart finds it in place.
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: procedure,
                hInstance: instance,
                lpszClassName: class,
                ..Default::default()
            });
            let hwnd = CreateWindowExW(
                style,
                class,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                instance,
                None,
            )
            .map_err(|error| format!("创建窗口失败：{error}"))?;
            Ok(Self {
                hwnd,
                shown: None,
                click_through,
                looked_above_at: None,
            })
        }
    }

    #[cfg(test)]
    pub(crate) fn is_click_through(&self) -> bool {
        self.click_through
    }

    /// Lets the mouse reach what lies below, or stops it at this window.
    pub(crate) fn set_click_through(&mut self, click_through: bool) {
        if self.click_through == click_through {
            return;
        }
        self.click_through = click_through;
        unsafe {
            let style = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let flag = WS_EX_TRANSPARENT.0 as isize;
            let style = if click_through {
                style | flag
            } else {
                style & !flag
            };
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, style);
        }
    }

    /// Whether the window still is where it was last painted. Windows may have
    /// moved or scaled it after a display change.
    pub(crate) fn undisturbed(&self) -> bool {
        self.shown.is_some_and(|expected| {
            unsafe { IsWindowVisible(self.hwnd) }.as_bool()
                && window_rect(self.hwnd) == Some(expected)
        })
    }

    pub(crate) fn show(&mut self, left: i32, top: i32, bitmap: &Bitmap) -> Result<(), String> {
        paint::present(self.hwnd, left, top, bitmap)?;
        if self.shown.is_none() || !unsafe { IsWindowVisible(self.hwnd) }.as_bool() {
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            unsafe { SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags) }
                .map_err(|error| format!("SetWindowPos: {error}"))?;
        }
        self.shown = Some(Rect {
            left,
            top,
            width: bitmap.width,
            height: bitmap.height,
        });
        Ok(())
    }

    /// Comes back above a game window that is kept on top itself: switching to
    /// it puts it above every panel that was shown before.
    pub(crate) fn keep_above(&mut self, game: HWND, now: u64) {
        let is_due = self
            .looked_above_at
            .is_none_or(|at| now.saturating_sub(at) >= ABOVE_INTERVAL_MS);
        if self.shown.is_none() || !is_due {
            return;
        }
        self.looked_above_at = Some(now);
        if !windows_above(game).contains(&self.hwnd) {
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            let _ = unsafe { SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags) };
        }
    }

    /// The painted text is only pixels; the caption lets other tools read it.
    pub(crate) fn set_caption(&self, text: &str) {
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(self.hwnd, PCWSTR(text.as_ptr())) };
    }

    pub(crate) fn hide(&mut self) {
        if self.shown.take().is_some() {
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
    }
}

/// Executable names by process id, looked up again every second.
#[derive(Default)]
pub(crate) struct ProcessNames {
    known: HashMap<u32, (String, u64)>,
}

impl ProcessNames {
    pub(crate) fn name(&mut self, pid: u32, now: u64) -> String {
        if pid == 0 {
            return "无".to_string();
        }
        self.known
            .retain(|_, (_, at)| now.saturating_sub(*at) < PROCESS_NAME_TTL_MS);
        let (name, _) = self.known.entry(pid).or_insert_with(|| {
            let name = executable_name(pid).unwrap_or_else(|| "未知".to_string());
            (name, now)
        });
        name.clone()
    }

    pub(crate) fn is_game(&mut self, pid: u32, now: u64) -> bool {
        self.name(pid, now).eq_ignore_ascii_case("D2R.exe")
    }
}

fn executable_name(pid: u32) -> Option<String> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let read = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        read.ok()?;
    }
    let path = String::from_utf16_lossy(&path[..length as usize]);
    path.rsplit('\\').next().map(str::to_string)
}

pub(crate) fn process_is_running(pid: u32) -> bool {
    const STILL_ACTIVE: u32 = 259;
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut code = 0;
        let read = GetExitCodeProcess(process, &mut code);
        let _ = CloseHandle(process);
        read.is_ok() && code == STILL_ACTIVE
    }
}

pub(crate) fn process_of(hwnd: HWND) -> u32 {
    let mut pid = 0;
    if !hwnd.is_invalid() {
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    }
    pid
}

pub(crate) fn window_rect(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
    Some(Rect {
        left: rect.left,
        top: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    })
}

pub(crate) fn client_rect(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    let mut origin = POINT::default();
    unsafe {
        GetClientRect(hwnd, &mut rect).ok()?;
        ClientToScreen(hwnd, &mut origin).ok().ok()?;
    }
    Some(Rect {
        left: origin.x,
        top: origin.y,
        width: rect.right,
        height: rect.bottom,
    })
}

/// Visible, restored windows in front of `limit`, front to back. An invalid
/// `limit` lists all of them.
pub(crate) fn windows_above(limit: HWND) -> Vec<HWND> {
    struct Scan {
        limit: HWND,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, context: LPARAM) -> BOOL {
        let scan = &mut *(context.0 as *mut Scan);
        if hwnd == scan.limit {
            return false.into();
        }
        if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
            scan.found.push(hwnd);
        }
        true.into()
    }
    let mut scan = Scan {
        limit,
        found: Vec::new(),
    };
    // Stopping early is reported as an error; the list is complete either way.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut scan as *mut Scan as isize)) };
    scan.found
}

pub(crate) fn cloaked(hwnd: HWND) -> bool {
    let mut value = 0u32;
    let read = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut value as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
    };
    read.is_ok() && value != 0
}

pub(crate) fn cursor() -> (i32, i32) {
    let mut point = POINT::default();
    let _ = unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}

pub(crate) fn release_capture() {
    let _ = unsafe { ReleaseCapture() };
}

pub(crate) fn describe(rect: &Rect) -> String {
    format!(
        "({}, {}) {}x{}",
        rect.left, rect.top, rect.width, rect.height
    )
}

/// Whether another game window in front of `below` covers a part of `place`.
pub(crate) fn covered_by_game(
    below: HWND,
    place: &Rect,
    mut is_other_game: impl FnMut(HWND) -> bool,
) -> bool {
    windows_above(below).into_iter().any(|hwnd| {
        if !window_rect(hwnd).is_some_and(|rect| rect.intersects(place))
            || !is_other_game(hwnd)
            || cloaked(hwnd)
        {
            return false;
        }
        // Without the invisible resize borders Windows adds around frames.
        crate::infrastructure::game_layout_windows::visible_window_rect(hwnd.0 as isize)
            .is_some_and(|rect| {
                place.intersects(&Rect {
                    left: rect.x,
                    top: rect.y,
                    width: rect.width as i32,
                    height: rect.height as i32,
                })
            })
    })
}

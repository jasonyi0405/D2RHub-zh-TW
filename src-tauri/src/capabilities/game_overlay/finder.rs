//! Finds the game window a panel belongs on.

use super::geometry::Rect;
use super::mover::Keys;
use super::window::{
    client_rect, covered_by_game, cursor, process_of, windows_above, ProcessNames,
};
use std::time::Instant;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetMessagePos, GetWindowTextW, IsIconic, IsWindowVisible,
};

/// Windows reports no foreground window for an instant while it switches.
const FOREGROUND_GAP_MS: u64 = 200;
const SEARCH_INTERVAL_MS: u64 = 250;
const MINIMIZED_CLIENT_HEIGHT: i32 = 200;

/// What a panel asks the system. Tests answer for it, so they can check every
/// rule without real input or a real game.
pub(crate) trait Desktop {
    /// Milliseconds from one monotonic clock.
    fn clock(&self) -> u64;
    fn foreground(&self) -> HWND;
    fn is_game(&mut self, hwnd: HWND) -> bool;
    fn is_own(&self, hwnd: HWND) -> bool;
    fn process(&self, hwnd: HWND) -> u32 {
        process_of(hwnd)
    }
    fn keys(&self) -> Keys;
    fn cursor(&self) -> (i32, i32);
    /// Where the mouse was when the message being handled was created.
    fn event_cursor(&self) -> (i32, i32);
    fn executable(&mut self, hwnd: HWND) -> String;
}

pub(crate) struct RealDesktop {
    started: Instant,
    processes: ProcessNames,
}

impl RealDesktop {
    pub(crate) fn new() -> Self {
        Self {
            started: Instant::now(),
            processes: ProcessNames::default(),
        }
    }
}

impl Desktop for RealDesktop {
    fn clock(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    fn foreground(&self) -> HWND {
        unsafe { GetForegroundWindow() }
    }

    fn is_game(&mut self, hwnd: HWND) -> bool {
        let now = self.clock();
        self.processes.is_game(process_of(hwnd), now)
    }

    fn is_own(&self, hwnd: HWND) -> bool {
        process_of(hwnd) == std::process::id()
    }

    fn keys(&self) -> Keys {
        let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
        Keys {
            ctrl: held(VK_CONTROL),
            alt: held(VK_MENU),
            shift: held(VK_SHIFT),
        }
    }

    fn cursor(&self) -> (i32, i32) {
        cursor()
    }

    fn event_cursor(&self) -> (i32, i32) {
        let packed = unsafe { GetMessagePos() };
        let signed = |half: u32| i32::from(half as u16 as i16);
        (signed(packed), signed(packed >> 16))
    }

    fn executable(&mut self, hwnd: HWND) -> String {
        let now = self.clock();
        self.processes.name(process_of(hwnd), now)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hidden {
    ForegroundIsNotGame,
    TargetNotOpen,
    Minimized,
    TooSmall,
    CoveredByGame,
}

impl Hidden {
    pub(crate) fn describe(self) -> &'static str {
        match self {
            Self::ForegroundIsNotGame => "前台不是 D2R 窗口",
            Self::TargetNotOpen => "找不到指定的游戏窗口",
            Self::Minimized => "游戏窗口已最小化",
            Self::TooSmall => "游戏窗口太小",
            Self::CoveredByGame => "位置被其他 D2R 窗口盖住",
        }
    }
}

/// Which game windows a panel may appear on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// The one in front.
    Foreground,
    /// Always the one with this title, while any game is in front.
    Title(String),
    /// Always the one of this process, while any game is in front.
    Process(u32),
}

impl Target {
    pub(crate) fn is(&self, desktop: &dyn Desktop, hwnd: HWND) -> bool {
        match self {
            Self::Foreground => true,
            Self::Title(title) => window_title(hwnd) == *title,
            Self::Process(pid) => desktop.process(hwnd) == *pid,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Found {
    pub hwnd: HWND,
    pub client: Rect,
    pub dpi: u32,
}

#[derive(Default)]
pub(crate) struct GameFinder {
    front: Option<HWND>,
    chosen: Option<HWND>,
    searched_at: Option<u64>,
    foreground_seen_at: u64,
}

impl GameFinder {
    /// With `preview`, D2RHub itself may be in front of the game.
    pub(crate) fn find(
        &mut self,
        desktop: &mut dyn Desktop,
        target: &Target,
        preview: bool,
        shown: bool,
    ) -> Result<Found, Hidden> {
        let now = desktop.clock();
        let foreground = desktop.foreground();
        let front = if foreground.is_invalid() {
            let gap = now.saturating_sub(self.foreground_seen_at) <= FOREGROUND_GAP_MS;
            self.front.filter(|_| shown && gap)
        } else {
            self.foreground_seen_at = now;
            if desktop.is_game(foreground) {
                Some(foreground)
            } else if preview && desktop.is_own(foreground) {
                self.behind_the_hub(desktop, now)
            } else {
                None
            }
        }
        .ok_or(Hidden::ForegroundIsNotGame)?;
        self.front = Some(front);

        let hwnd = match target {
            Target::Foreground => front,
            _ => self
                .choose(desktop, front, target, now)
                .ok_or(Hidden::TargetNotOpen)?,
        };
        let client = client_rect(hwnd).ok_or(Hidden::TargetNotOpen)?;
        if unsafe { IsIconic(hwnd) }.as_bool() {
            return Err(Hidden::Minimized);
        }
        if client.height < MINIMIZED_CLIENT_HEIGHT {
            return Err(Hidden::TooSmall);
        }
        Ok(Found {
            hwnd,
            client,
            dpi: unsafe { GetDpiForWindow(hwnd) },
        })
    }

    /// Whether another game window hides this part of a window that is not in
    /// front.
    pub(crate) fn covered(&self, desktop: &mut dyn Desktop, found: &Found, place: &Rect) -> bool {
        desktop.foreground() != found.hwnd
            && covered_by_game(found.hwnd, place, |hwnd| desktop.is_game(hwnd))
    }

    fn behind_the_hub(&mut self, desktop: &mut dyn Desktop, now: u64) -> Option<HWND> {
        if let Some(known) = self.front.filter(|hwnd| open_game(desktop, *hwnd)) {
            return Some(known);
        }
        self.front = None;
        self.search(desktop, now, &Target::Foreground)
    }

    fn choose(
        &mut self,
        desktop: &mut dyn Desktop,
        front: HWND,
        target: &Target,
        now: u64,
    ) -> Option<HWND> {
        if target.is(desktop, front) {
            self.chosen = Some(front);
            return Some(front);
        }
        if let Some(known) = self.chosen.filter(|hwnd| target.is(desktop, *hwnd)) {
            return Some(known);
        }
        self.chosen = None;
        self.chosen = self.search(desktop, now, target);
        self.chosen
    }

    fn search(&mut self, desktop: &mut dyn Desktop, now: u64, target: &Target) -> Option<HWND> {
        if self
            .searched_at
            .is_some_and(|at| now.saturating_sub(at) < SEARCH_INTERVAL_MS)
        {
            return None;
        }
        self.searched_at = Some(now);
        windows_above(HWND::default())
            .into_iter()
            .find(|hwnd| target.is(desktop, *hwnd) && open_game(desktop, *hwnd))
    }
}

fn open_game(desktop: &mut dyn Desktop, hwnd: HWND) -> bool {
    let open = unsafe { IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() };
    open && client_rect(hwnd).is_some_and(|client| client.height >= MINIMIZED_CLIENT_HEIGHT)
        && desktop.is_game(hwnd)
}

/// Titles hold account names: never write them to the log.
pub(crate) fn window_title(hwnd: HWND) -> String {
    let mut text = [0u16; 512];
    let length = unsafe { GetWindowTextW(hwnd, &mut text) };
    String::from_utf16_lossy(&text[..length.max(0) as usize])
}

/// Titles of the open game windows, front to back.
pub(crate) fn game_window_titles() -> Vec<String> {
    let mut desktop = RealDesktop::new();
    let mut titles: Vec<String> = Vec::new();
    for hwnd in windows_above(HWND::default()) {
        let title = window_title(hwnd);
        if !title.is_empty() && !titles.contains(&title) && desktop.is_game(hwnd) {
            titles.push(title);
        }
    }
    titles
}

//! Native windows of the room button, on their own thread and message loop.
//!
//! Nothing here may activate a window: the game must keep the foreground
//! through every press. All coordinates are physical pixels.

use super::model::{
    place, tip_origin, unit_scale, Click, Face, Interaction, Rect, RightClick, Tip,
};
use super::paint::{self, Artwork};
use super::settings::FloatButtonStore;
use super::{FloatButtonHost, Language, PrimaryGame, StopReason, LOG_MODULE};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, BOOL, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumWindows, GetClientRect,
    GetCursorPos, GetForegroundWindow, GetMessageW, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, LoadCursorW, PostQuitMessage, RegisterClassW, SetCursor, SetTimer,
    SetWindowPos, SetWindowTextW, ShowWindow, HWND_TOPMOST, IDC_ARROW, IDC_SIZEALL, MA_NOACTIVATE,
    MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, WM_CAPTURECHANGED,
    WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const BUTTON_CLASS: PCWSTR = w!("D2RHubRoomFloatButton");
const TIP_CLASS: PCWSTR = w!("D2RHubRoomFloatButtonTip");

const TICK_MS: u32 = 50;
const PRIMARY_REFRESH_MS: u64 = 250;
const PROCESS_NAME_TTL_MS: u64 = 1_000;
/// Windows reports no foreground window for an instant while it switches.
const FOREGROUND_GAP_MS: u64 = 200;
/// The button's place is logged again once it stayed elsewhere for this long.
const PLACE_SETTLED_MS: u64 = 1_000;
const MINIMIZED_CLIENT_HEIGHT: i32 = 200;
/// `WM_MOUSELEAVE` lives behind a common-controls feature of the bindings.
const WM_MOUSELEAVE: u32 = 0x02A3;

const RUN: u8 = 0;
const STOP_SWITCHED_OFF: u8 = 1;
const STOP_MODULE: u8 = 2;

pub(super) struct Worker {
    stop: Arc<AtomicU8>,
    handle: JoinHandle<()>,
}

impl Worker {
    pub(super) fn start(
        store: Arc<FloatButtonStore>,
        host: Arc<dyn FloatButtonHost>,
    ) -> Result<Self, String> {
        let stop = Arc::new(AtomicU8::new(RUN));
        let signal = stop.clone();
        let handle = std::thread::Builder::new()
            .name("room-float-button".to_string())
            .spawn(move || {
                if let Err(error) = run(store, host, signal) {
                    log("ERROR", &format!("浮动按钮无法运行：{error}"));
                }
            })
            .map_err(|error| format!("创建浮动按钮线程失败：{error}"))?;
        Ok(Self { stop, handle })
    }

    pub(super) fn is_running(&self) -> bool {
        !self.handle.is_finished()
    }

    pub(super) fn stop(self, reason: StopReason) {
        let reason = match reason {
            StopReason::SwitchedOff => STOP_SWITCHED_OFF,
            StopReason::ModuleStopped => STOP_MODULE,
        };
        self.stop.store(reason, Ordering::Release);
        if self.handle.join().is_err() {
            log("ERROR", "浮动按钮线程异常退出");
        }
    }
}

fn log(level: &str, message: &str) {
    crate::logger::log_msg(level, LOG_MODULE, message);
}

thread_local! {
    static BUTTON: RefCell<Option<ButtonWindow>> = const { RefCell::new(None) };
}

fn run(
    store: Arc<FloatButtonStore>,
    host: Arc<dyn FloatButtonHost>,
    stop: Arc<AtomicU8>,
) -> Result<(), String> {
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let artwork = Artwork::load()?;
    let button = Layer::create(BUTTON_CLASS, false)?;
    let tip = Layer::create(TIP_CLASS, true)?;
    let hwnd = button.hwnd;
    let window = ButtonWindow::new(store, host, stop.clone(), artwork, button, tip);
    BUTTON.set(Some(window));
    log("INFO", "浮动按钮已启动");

    let result = if unsafe { SetTimer(hwnd, 1, TICK_MS, None) } == 0 {
        Err("无法创建计时器".to_string())
    } else {
        let mut message = MSG::default();
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
            unsafe { DispatchMessageW(&message) };
        }
        Ok(())
    };

    if let Some(window) = BUTTON.take() {
        for layer in [window.tip, window.button] {
            let _ = unsafe { DestroyWindow(layer.hwnd) };
        }
    }
    let reason = match stop.load(Ordering::Acquire) {
        STOP_SWITCHED_OFF => "设置中的开关已关闭",
        STOP_MODULE => "自动跟房模块已停止",
        _ => "线程自行结束",
    };
    log("INFO", &format!("浮动按钮已移除：{reason}"));
    result
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // The suggested rectangle is ignored; the next tick measures again.
        WM_DPICHANGED => return LRESULT(0),
        _ => {}
    }
    // Win32 calls made while handling one message can deliver another to this
    // same procedure. Those nested messages take the default path.
    let handled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        BUTTON.with(|slot| {
            let mut slot = slot.try_borrow_mut().ok()?;
            let window = slot.as_mut()?;
            if window.button.hwnd != hwnd {
                return None;
            }
            window.handle(message)
        })
    }));
    match handled {
        Ok(Some(result)) => result,
        Ok(None) => DefWindowProcW(hwnd, message, wparam, lparam),
        Err(_) => {
            log("ERROR", "浮动按钮处理消息时异常，已停止");
            PostQuitMessage(1);
            LRESULT(0)
        }
    }
}

/// A top-most window that never takes focus and is painted as a whole.
struct Layer {
    hwnd: HWND,
    shown: Option<Rect>,
}

impl Layer {
    fn create(class: PCWSTR, click_through: bool) -> Result<Self, String> {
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
                lpfnWndProc: Some(window_proc),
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
            Ok(Self { hwnd, shown: None })
        }
    }

    /// Whether the window still is where it was last painted. Windows may have
    /// moved or scaled it after a display change.
    fn undisturbed(&self) -> bool {
        self.shown.is_some_and(|expected| {
            unsafe { IsWindowVisible(self.hwnd) }.as_bool()
                && window_rect(self.hwnd) == Some(expected)
        })
    }

    fn show(&mut self, left: i32, top: i32, bitmap: &paint::Bitmap) -> Result<(), String> {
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

    /// The painted text is only pixels; the caption lets other tools read it.
    fn set_caption(&self, text: &str) {
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let _ = unsafe { SetWindowTextW(self.hwnd, PCWSTR(text.as_ptr())) };
    }

    fn hide(&mut self) {
        if self.shown.take().is_some() {
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hidden {
    ForegroundIsNotGame,
    PrimaryNotConfigured,
    PrimaryNotRunning,
    PrimaryMinimized,
    CoveredByGame,
}

impl Hidden {
    fn describe(self) -> &'static str {
        match self {
            Self::ForegroundIsNotGame => "前台不是 D2R 窗口",
            Self::PrimaryNotConfigured => "自动跟房没有设置主号",
            Self::PrimaryNotRunning => {
                "找不到主号的游戏窗口（主号未运行，或 D2RHub 重启后还没有重新识别）"
            }
            Self::PrimaryMinimized => "主号窗口已最小化",
            Self::CoveredByGame => "按钮位置被其他 D2R 窗口盖住",
        }
    }
}

#[derive(Clone, Copy)]
struct PrimaryWindow {
    hwnd: HWND,
    pid: u32,
}

#[derive(Clone, Copy, PartialEq)]
struct Drawn {
    face: Face,
    language: Language,
    client: Rect,
}

struct ButtonWindow {
    store: Arc<FloatButtonStore>,
    host: Arc<dyn FloatButtonHost>,
    stop: Arc<AtomicU8>,
    clock: Instant,
    artwork: Artwork,
    button: Layer,
    tip: Layer,
    interaction: Interaction,
    units: f64,
    revision: u64,
    processes: ProcessNames,
    primary: PrimaryGame,
    primary_read_at: Option<u64>,
    primary_window: Option<PrimaryWindow>,
    client: Rect,
    drawn: Option<Drawn>,
    foreground_seen_at: u64,
    logged: Option<Result<(), Hidden>>,
    logged_place: Rect,
    place_changed_at: Option<(Rect, u64)>,
    paint_failed: bool,
}

impl ButtonWindow {
    fn new(
        store: Arc<FloatButtonStore>,
        host: Arc<dyn FloatButtonHost>,
        stop: Arc<AtomicU8>,
        artwork: Artwork,
        button: Layer,
        tip: Layer,
    ) -> Self {
        let (settings, revision) = store.placement();
        Self {
            store,
            host,
            stop,
            clock: Instant::now(),
            artwork,
            button,
            tip,
            interaction: Interaction::new(settings.position),
            units: settings.size.units(),
            revision,
            processes: ProcessNames::default(),
            primary: PrimaryGame::NotRunning,
            primary_read_at: None,
            primary_window: None,
            client: Rect::default(),
            drawn: None,
            foreground_seen_at: 0,
            logged: None,
            logged_place: Rect::default(),
            place_changed_at: None,
            paint_failed: false,
        }
    }

    fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }

    fn handle(&mut self, message: u32) -> Option<LRESULT> {
        let now = self.now();
        match message {
            WM_TIMER => self.step(),
            WM_MOUSEMOVE => {
                let entered = self.pointer_entered();
                let size = self.place().width;
                let dragged = self.interaction.dragged(now, cursor(), &self.client, size);
                if entered || dragged {
                    self.step();
                }
            }
            WM_MOUSELEAVE => {
                self.interaction.pointer_left();
                self.step();
            }
            WM_LBUTTONDOWN => {
                self.pointer_entered();
                let place = self.place();
                if self.interaction.left_down(now, cursor(), &place) {
                    unsafe { SetCapture(self.button.hwnd) };
                }
                self.step();
            }
            WM_LBUTTONUP => {
                if self.interaction.is_dragging() {
                    release_capture();
                }
                let running = self.host.workflow_running();
                if let Some(click) = self.interaction.left_up(now, running) {
                    self.clicked(click);
                }
                self.step();
            }
            WM_CAPTURECHANGED => self.interaction.drag_ended(now),
            WM_RBUTTONDOWN => self.interaction.right_down(),
            WM_RBUTTONUP => {
                let dragging = self.interaction.is_dragging();
                match self.interaction.right_up(now) {
                    Some(RightClick::StartedMoving) => log("INFO", "进入移动模式"),
                    Some(RightClick::Pinned) => self.pinned("按下右键", dragging),
                    None => {}
                }
                self.step();
            }
            WM_SETCURSOR => {
                let shape = if self.interaction.is_moving() {
                    IDC_SIZEALL
                } else {
                    IDC_ARROW
                };
                unsafe {
                    if let Ok(shape) = LoadCursorW(None, shape) {
                        SetCursor(shape);
                    }
                }
                return Some(LRESULT(1));
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn pointer_entered(&mut self) -> bool {
        let entered = self.interaction.pointer_entered();
        if entered {
            let mut request = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.button.hwnd,
                dwHoverTime: 0,
            };
            let _ = unsafe { TrackMouseEvent(&mut request) };
        }
        entered
    }

    fn place(&self) -> Rect {
        place(&self.client, &self.interaction.position, self.units)
    }

    /// Brings the windows in line with the game, the settings and the workflow.
    fn step(&mut self) {
        let now = self.now();
        if self.stop.load(Ordering::Acquire) != RUN {
            self.pin("按钮停止");
            self.button.hide();
            self.tip.hide();
            unsafe { PostQuitMessage(0) };
            return;
        }
        self.apply_settings();
        if self.interaction.move_timed_out(now) {
            self.pin("15 秒没有操作");
        }
        match self.look_for_game(now) {
            Ok(()) => {
                self.draw(now);
                self.log_place(now);
            }
            Err(hidden) => {
                self.pin("按钮需要隐藏");
                self.interaction.hidden();
                self.button.hide();
                self.tip.hide();
                self.drawn = None;
                self.place_changed_at = None;
                self.log_hidden(hidden, now);
            }
        }
    }

    fn apply_settings(&mut self) {
        let (settings, revision) = self.store.placement();
        self.units = settings.size.units();
        if revision != self.revision {
            // The position was reset in the settings; do not pin over it.
            self.revision = revision;
            if self.interaction.is_dragging() {
                release_capture();
            }
            self.interaction.pin();
        }
        if !self.interaction.is_moving() {
            self.interaction.position = settings.position;
        }
    }

    fn pin(&mut self, why: &str) {
        let dragging = self.interaction.is_dragging();
        if self.interaction.pin() {
            self.pinned(why, dragging);
        }
    }

    fn pinned(&mut self, why: &str, dragging: bool) {
        if dragging {
            release_capture();
        }
        let position = self.interaction.position;
        log(
            "INFO",
            &format!(
                "已固定位置（{why}）：基准 {}，横向 {:.1}，离上缘 {:.1} 单位",
                position.anchor, position.offset_x, position.offset_y
            ),
        );
        if let Err(error) = self.store.pin(position, self.revision) {
            log("WARN", &error);
        }
    }

    /// Measures the creator's window, or says why the button must not show.
    fn look_for_game(&mut self, now: u64) -> Result<(), Hidden> {
        let foreground = unsafe { GetForegroundWindow() };
        if foreground.is_invalid() {
            if self.button.shown.is_none()
                || now.saturating_sub(self.foreground_seen_at) > FOREGROUND_GAP_MS
            {
                return Err(Hidden::ForegroundIsNotGame);
            }
        } else {
            self.foreground_seen_at = now;
            if !self.processes.is_game(process_of(foreground), now) {
                return Err(Hidden::ForegroundIsNotGame);
            }
        }

        let primary = self.primary_window(now)?;
        let client = client_rect(primary.hwnd).ok_or(Hidden::PrimaryNotRunning)?;
        if unsafe { IsIconic(primary.hwnd) }.as_bool() || client.height < MINIMIZED_CLIENT_HEIGHT {
            return Err(Hidden::PrimaryMinimized);
        }
        self.client = client;
        if self.covered(primary, now) {
            return Err(Hidden::CoveredByGame);
        }
        Ok(())
    }

    /// The window of the process registered for the creator account. Titles
    /// and sizes are never used to guess it.
    fn primary_window(&mut self, now: u64) -> Result<PrimaryWindow, Hidden> {
        let due = self
            .primary_read_at
            .is_none_or(|at| now.saturating_sub(at) >= PRIMARY_REFRESH_MS);
        if due {
            self.primary = self.host.primary_game();
            self.primary_read_at = Some(now);
        }
        let pid = match self.primary {
            PrimaryGame::NotConfigured => return Err(Hidden::PrimaryNotConfigured),
            PrimaryGame::NotRunning => return Err(Hidden::PrimaryNotRunning),
            PrimaryGame::Running(pid) => pid,
        };
        if let Some(known) = self.primary_window.filter(|known| {
            known.pid == pid
                && process_of(known.hwnd) == pid
                && unsafe { IsWindowVisible(known.hwnd) }.as_bool()
        }) {
            return Ok(known);
        }
        self.primary_window = None;
        if !self.processes.is_game(pid, now) {
            return Err(Hidden::PrimaryNotRunning);
        }
        let hwnd =
            crate::infrastructure::system::find_game_hwnd(pid).ok_or(Hidden::PrimaryNotRunning)?;
        let found = PrimaryWindow {
            hwnd: HWND(hwnd as *mut _),
            pid,
        };
        self.primary_window = Some(found);
        Ok(found)
    }

    /// Whether another game window in front of the creator's covers the button.
    fn covered(&mut self, primary: PrimaryWindow, now: u64) -> bool {
        let place = self.place();
        windows_above(primary.hwnd).into_iter().any(|hwnd| {
            if !window_rect(hwnd).is_some_and(|rect| rect.intersects(&place)) {
                return false;
            }
            let pid = process_of(hwnd);
            if pid == primary.pid || !self.processes.is_game(pid, now) || cloaked(hwnd) {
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

    fn draw(&mut self, now: u64) {
        let place = self.place();
        let running = self.host.workflow_running();
        let auto_followers = self.host.auto_followers();
        let next = Drawn {
            face: self.interaction.face(now, running, auto_followers),
            language: Language::current(),
            client: self.client,
        };
        if self.drawn == Some(next)
            && self.button.shown == Some(place)
            && self.button.undisturbed()
            && (next.face.tip.is_none() || self.tip.undisturbed())
        {
            return;
        }
        match self.paint(place, next) {
            Ok(()) => {
                self.drawn = Some(next);
                self.paint_failed = false;
            }
            Err(error) => {
                self.drawn = None;
                if !std::mem::replace(&mut self.paint_failed, true) {
                    log("ERROR", &format!("绘制浮动按钮失败：{error}"));
                }
            }
        }
    }

    fn paint(&mut self, place: Rect, next: Drawn) -> Result<(), String> {
        let face = next.face;
        let bitmap = self
            .artwork
            .button(face.confirm, face.frame, face.moving, place.width);
        self.button.show(place.left, place.top, &bitmap)?;
        let Some(tip) = face.tip else {
            self.tip.hide();
            return Ok(());
        };
        let text = tip_text(tip, next.language);
        let bitmap = paint::tip(text, next.language, unit_scale(&self.client))?;
        let (left, top) = tip_origin(&self.client, &place, bitmap.width, bitmap.height);
        self.tip.set_caption(text);
        self.tip.show(left, top, &bitmap)
    }

    fn clicked(&mut self, click: Click) {
        let state = self.describe_state();
        match click {
            Click::Armed => log("INFO", &format!("第一下，等待再按一次；{state}")),
            Click::CoolingDown => log(
                "INFO",
                &format!("已忽略，没有执行开房：3 秒内才触发过；{state}"),
            ),
            Click::WorkflowRunning => log(
                "INFO",
                &format!("已忽略，没有执行开房：跟房流程还在进行；{state}"),
            ),
            Click::Fire => match self.host.press_create_hotkey() {
                Ok(()) => log("INFO", &format!("第二下，已交给创建房间热键执行；{state}")),
                Err(error) => {
                    log("WARN", &format!("第二下，没有执行开房：{error}；{state}"));
                    crate::logger::report_background_error("自动跟房", &error);
                }
            },
        }
    }

    /// Window titles hold account names, so only executables are described.
    fn describe_state(&mut self) -> String {
        let now = self.now();
        let foreground = process_of(unsafe { GetForegroundWindow() });
        let name = self.processes.name(foreground, now);
        let owner = if self.primary_window.is_some_and(|it| it.pid == foreground) {
            "主号"
        } else {
            "不是主号"
        };
        let minimized = self
            .primary_window
            .is_some_and(|it| unsafe { IsIconic(it.hwnd) }.as_bool());
        let minimized = if minimized { "是" } else { "否" };
        format!("前台={name}（{owner}），主号窗口最小化={minimized}")
    }

    fn log_hidden(&mut self, hidden: Hidden, now: u64) {
        if self.logged == Some(Err(hidden)) {
            return;
        }
        let mut text = format!("隐藏按钮：{}", hidden.describe());
        if hidden == Hidden::ForegroundIsNotGame {
            let foreground = process_of(unsafe { GetForegroundWindow() });
            text.push_str(&format!("（{}）", self.processes.name(foreground, now)));
        }
        if self.logged == Some(Ok(())) {
            text.push_str(&format!("；原位置 {}", describe(&self.logged_place)));
        }
        log("INFO", &text);
        self.logged = Some(Err(hidden));
    }

    fn log_place(&mut self, now: u64) {
        let Some(place) = self.button.shown else {
            return;
        };
        if self.logged != Some(Ok(())) {
            self.logged = Some(Ok(()));
            self.log_shown("显示按钮", place);
        } else if place == self.logged_place {
            self.place_changed_at = None;
        } else {
            match self.place_changed_at {
                Some((seen, at)) if seen == place => {
                    if now.saturating_sub(at) >= PLACE_SETTLED_MS {
                        self.log_shown("按钮已移到新位置", place);
                    }
                }
                _ => self.place_changed_at = Some((place, now)),
            }
        }
    }

    fn log_shown(&mut self, what: &str, place: Rect) {
        self.logged_place = place;
        self.place_changed_at = None;
        log(
            "INFO",
            &format!(
                "{what}：{}；主号客户区 {}",
                describe(&place),
                describe(&self.client)
            ),
        );
    }
}

fn describe(rect: &Rect) -> String {
    format!(
        "({}, {}) {}x{}",
        rect.left, rect.top, rect.width, rect.height
    )
}

fn tip_text(tip: Tip, language: Language) -> &'static str {
    let [traditional, simplified, english] = match tip {
        Tip::Idle {
            auto_followers: true,
        } => [
            "開新房（連按兩下）\n小號會自動跟進來\n按右鍵可以移動位置",
            "开新房（连按两下）\n小号会自动跟进来\n按右键可以移动位置",
            "New room (click twice)\nFollowers join automatically\nRight-click to move",
        ],
        Tip::Idle {
            auto_followers: false,
        } => [
            "開新房（連按兩下）\n小號要另外按跟房熱鍵\n按右鍵可以移動位置",
            "开新房（连按两下）\n小号要另外按跟房热键\n按右键可以移动位置",
            "New room (click twice)\nPress the follow hotkey for followers\nRight-click to move",
        ],
        Tip::PressAgain => [
            "再按一次就開新房",
            "再按一次就开新房",
            "Click again for a new room",
        ],
        Tip::Running => ["開新房中…", "开新房中…", "Opening a new room…"],
        Tip::Moving => [
            "拖到想要的位置\n再按一次右鍵釘選",
            "拖到想要的位置\n再按一次右键固定",
            "Drag it where you want\nRight-click again to pin",
        ],
    };
    match language {
        Language::Traditional => traditional,
        Language::Simplified => simplified,
        Language::English => english,
    }
}

/// Executable names by process id, looked up again every second.
#[derive(Default)]
struct ProcessNames {
    known: HashMap<u32, (String, u64)>,
}

impl ProcessNames {
    fn name(&mut self, pid: u32, now: u64) -> String {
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

    fn is_game(&mut self, pid: u32, now: u64) -> bool {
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

fn process_of(hwnd: HWND) -> u32 {
    let mut pid = 0;
    if !hwnd.is_invalid() {
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    }
    pid
}

fn window_rect(hwnd: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
    Some(Rect {
        left: rect.left,
        top: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    })
}

fn client_rect(hwnd: HWND) -> Option<Rect> {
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

/// Visible, restored windows in front of `limit`, front to back.
fn windows_above(limit: HWND) -> Vec<HWND> {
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

fn cloaked(hwnd: HWND) -> bool {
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

fn cursor() -> (i32, i32) {
    let mut point = POINT::default();
    let _ = unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}

fn release_capture() {
    let _ = unsafe { ReleaseCapture() };
}

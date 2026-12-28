//! Checks of the room button with real mouse input on stand-in game windows.
//!
//! They move the mouse and switch the foreground window for about two minutes,
//! so they never run by default. No keyboard input reaches a game and the room
//! workflow's Windows half is replaced by counters:
//!
//! `cargo test --lib float_button_live -- --ignored --test-threads=1 --nocapture`

use super::*;
use crate::capabilities::room_float_button::FloatButtonSize;
use ::windows::core::{w, PCWSTR};
use ::windows::Win32::Foundation::{
    CloseHandle, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_OBJECT_0, WPARAM,
};
use ::windows::Win32::Graphics::Gdi::{
    BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DeleteDC,
    DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER,
    CAPTUREBLT, DIB_RGB_COLORS, SRCCOPY,
};
use ::windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenThread, WaitForSingleObject, THREAD_SYNCHRONIZE,
};
use ::windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, SetThreadDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use ::windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, mouse_event, GetAsyncKeyState, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSE_EVENT_FLAGS,
};
use ::windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRect, CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW,
    GetClientRect, GetCursorPos, GetForegroundWindow, GetMessageW, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostQuitMessage, RegisterClassW,
    SetCursorPos, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, WindowFromPoint, MSG,
    SC_KEYMENU, SET_WINDOW_POS_FLAGS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SW_MAXIMIZE,
    SW_MINIMIZE, SW_RESTORE, WM_ACTIVATE, WM_DESTROY, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS,
    WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_SIZE, WM_SYSCOMMAND,
    WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WM_XBUTTONDOWN, WNDCLASSW, WS_EX_APPWINDOW,
    WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::AtomicUsize;
use std::sync::OnceLock;

const FAKE_GAME: &str = "D2RHUB_FAKE_GAME";
const THIS_MODULE: &str = "capabilities::room_automation_runtime::float_button_live_tests";
const F24: u8 = 0x87;

// ── Stand-in game: a separate process whose executable is named D2R.exe ──

#[derive(serde::Serialize, serde::Deserialize)]
struct FakeGame {
    title: String,
    /// Outer rectangle for borderless windows, client size otherwise.
    bounds: [i32; 4],
    borderless: bool,
    dpi: isize,
    log: PathBuf,
}

static FAKE_LOG: OnceLock<Mutex<std::fs::File>> = OnceLock::new();

fn fake_log(event: &str) {
    if let Some(log) = FAKE_LOG.get() {
        let _ = writeln!(log.lock(), "{event}");
    }
}

unsafe extern "system" fn fake_game_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_ACTIVATE => fake_log(&format!("activate {}", wparam.0 & 0xffff)),
        WM_KILLFOCUS => fake_log("killfocus"),
        WM_SIZE => fake_log(&format!("size {}", wparam.0)),
        WM_LBUTTONDOWN => fake_log("left"),
        WM_RBUTTONDOWN => fake_log("right"),
        WM_MOUSEWHEEL => {
            fake_log("wheel");
            fake_log(&format!("turned {}", (wparam.0 >> 16) as i16));
        }
        WM_MBUTTONDOWN => fake_log("middle"),
        WM_XBUTTONDOWN => fake_log(&format!("side {}", wparam.0 >> 16)),
        WM_KEYDOWN | WM_SYSKEYDOWN => fake_log(&format!("down {:02X}", wparam.0)),
        WM_KEYUP | WM_SYSKEYUP => fake_log(&format!("up {:02X}", wparam.0)),
        // F10 or Alt would open the menu of the title bar and swallow keys.
        WM_SYSCOMMAND if wparam.0 & 0xFFF0 == SC_KEYMENU as usize => return LRESULT(0),
        WM_TIMER | WM_DESTROY => PostQuitMessage(0),
        _ => {}
    }
    DefWindowProcW(hwnd, message, wparam, lparam)
}

#[test]
#[ignore = "stand-in game process that the live checks start themselves"]
fn fake_game_window() {
    let Ok(spec) = std::env::var(FAKE_GAME) else {
        return;
    };
    let spec: FakeGame = serde_json::from_str(&spec).unwrap();
    let _ = FAKE_LOG.set(Mutex::new(std::fs::File::create(&spec.log).unwrap()));
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT(spec.dpi as *mut _)).unwrap();
        let class = w!("D2RHubFakeGame");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(fake_game_proc),
            hInstance: HINSTANCE::default(),
            lpszClassName: class,
            hbrBackground: CreateSolidBrush(::windows::Win32::Foundation::COLORREF(0x0030_423A)),
            ..Default::default()
        });
        let [left, top, width, height] = spec.bounds;
        let style = if spec.borderless {
            WS_POPUP
        } else {
            WS_OVERLAPPEDWINDOW
        };
        let mut outer = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        AdjustWindowRect(&mut outer, style, false).unwrap();
        let title = wide(&spec.title);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class,
            PCWSTR(title.as_ptr()),
            style | WS_VISIBLE,
            left,
            top,
            outer.right - outer.left,
            outer.bottom - outer.top,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        // Never outlive a test run that was killed.
        SetTimer(hwnd, 1, 240_000, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub(crate) struct Game {
    process: std::process::Child,
    hwnd: isize,
    log: PathBuf,
}

impl Game {
    pub(crate) fn start(root: &Path, executable: &str, title: &str, bounds: [i32; 4]) -> Self {
        Self::start_as(root, executable, title, bounds, false, -4)
    }

    pub(crate) fn start_as(
        root: &Path,
        executable: &str,
        title: &str,
        bounds: [i32; 4],
        borderless: bool,
        dpi: isize,
    ) -> Self {
        let program = root.join(executable);
        if !program.exists() {
            std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        }
        let log = root.join(format!("{title}.events.txt"));
        let spec = FakeGame {
            title: title.to_string(),
            bounds,
            borderless,
            dpi,
            log: log.clone(),
        };
        let process = std::process::Command::new(program)
            .args(["--ignored", "--exact"])
            .arg(format!("{THIS_MODULE}::fake_game_window"))
            .env(FAKE_GAME, serde_json::to_string(&spec).unwrap())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let mut hwnd = None;
        let pid = process.id();
        wait(15_000, || {
            hwnd = crate::infrastructure::system::find_game_hwnd(pid);
            hwnd.is_some()
        });
        Self {
            process,
            hwnd: hwnd.expect("the stand-in game did not open a window"),
            log,
        }
    }

    pub(crate) fn pid(&self) -> u32 {
        self.process.id()
    }

    pub(crate) fn hwnd(&self) -> HWND {
        HWND(self.hwnd as *mut _)
    }

    pub(crate) fn events(&self, name: &str) -> usize {
        let all = self.all_events();
        all.iter().filter(|line| *line == name).count()
    }

    pub(crate) fn all_events(&self) -> Vec<String> {
        let log = std::fs::read_to_string(&self.log).unwrap_or_default();
        log.lines().map(str::to_string).collect()
    }

    /// Left, top, width and height of the client area in physical pixels.
    pub(crate) fn client(&self) -> [i32; 4] {
        let mut rect = RECT::default();
        let mut origin = POINT::default();
        unsafe {
            GetClientRect(self.hwnd(), &mut rect).unwrap();
            let _ = ClientToScreen(self.hwnd(), &mut origin);
        }
        [origin.x, origin.y, rect.right, rect.bottom]
    }

    pub(crate) fn unit(&self) -> f64 {
        f64::from(self.client()[3]) / 2160.0
    }

    /// Screen point of a position given in units from the client corner.
    fn at_units(&self, x: f64, y: f64) -> (i32, i32) {
        let [left, top, ..] = self.client();
        let unit = self.unit();
        (left + (x * unit) as i32, top + (y * unit) as i32)
    }

    pub(crate) fn set_window(&self, left: i32, top: i32, size: Option<(i32, i32)>) {
        let (width, height) = size.unwrap_or_default();
        let mut flags: SET_WINDOW_POS_FLAGS = SWP_NOZORDER | SWP_NOACTIVATE;
        if size.is_none() {
            flags |= SWP_NOSIZE;
        }
        unsafe { SetWindowPos(self.hwnd(), None, left, top, width, height, flags) }.unwrap();
    }

    pub(crate) fn show(&self, command: ::windows::Win32::UI::WindowsAndMessaging::SHOW_WINDOW_CMD) {
        let _ = unsafe { ShowWindow(self.hwnd(), command) };
    }

    /// F24 only earns the right to change the foreground window.
    pub(crate) fn to_front(&self) {
        unsafe {
            keybd_event(F24, 0, KEYBD_EVENT_FLAGS(0), 0);
            let _ = SetForegroundWindow(self.hwnd());
            keybd_event(F24, 0, KEYEVENTF_KEYUP, 0);
        }
        wait(800, || self.is_front());
    }

    pub(crate) fn is_front(&self) -> bool {
        unsafe { GetForegroundWindow() == self.hwnd() }
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

// ── Runtime with a counting Windows half ──

struct LiveHost {
    pids: Mutex<BTreeMap<String, u32>>,
    rooms: AtomicUsize,
    followers: AtomicUsize,
    prepared: Mutex<String>,
    foreground_checked_on: Mutex<Vec<String>>,
}

impl RuntimeHost for LiveHost {
    fn registered_pid(&self, account_id: &str) -> Option<u32> {
        self.pids.lock().get(account_id).copied()
    }

    fn account_shortcuts(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn existing_account_ids(&self) -> Result<Vec<String>, String> {
        Ok(vec!["main".into(), "follower".into()])
    }

    fn canonicalize_and_validate_accounts(
        &self,
        config: &mut RoomAutomationConfig,
    ) -> Result<(), String> {
        config
            .validate(std::iter::empty::<&str>())
            .map_err(|error| error.to_string())
    }

    fn running_instance(&self, account_id: &str) -> Result<RunningInstance, String> {
        Ok(RunningInstance {
            account_id: account_id.to_string(),
            pid: self.registered_pid(account_id).ok_or("not running")?,
            launch: None,
        })
    }

    fn foreground_is_game(&self) -> bool {
        let thread = std::thread::current().name().unwrap_or("").to_string();
        self.foreground_checked_on.lock().push(thread);
        windows::foreground_is_game()
    }

    fn prepare_background_room(
        &self,
        _config: &RoomAutomationConfig,
        _primary_pid: u32,
        _follower_pids: &[u32],
        room_name: &str,
        cancel: &CancellationSignal,
    ) -> Result<(), String> {
        cancel.check_active()?;
        *self.prepared.lock() = room_name.to_string();
        self.rooms.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    fn validate_prepared_follower(&self, _account: &str, room_name: &str) -> Result<(), String> {
        (*self.prepared.lock() == room_name)
            .then_some(())
            .ok_or_else(|| "stale form".to_string())
    }

    fn run_follower(
        &self,
        _config: &RoomAutomationConfig,
        _account_id: &str,
        _pid: u32,
        _room_name: &str,
        cancel: &CancellationSignal,
    ) -> Result<(), String> {
        cancel.check_active()?;
        self.followers.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }
}

struct QuietBridge;

impl RuntimeBridge for QuietBridge {
    fn publish_status(&self, _status: &WorkflowStatus) {}
    fn publish_config(&self, _snapshot: &RoomAutomationConfigSnapshot) {}
    fn apply_requested(&self, _enabled: bool) -> Result<(), String> {
        Ok(())
    }
}

struct Rig {
    manager: Arc<RoomAutomationManager>,
    host: Arc<LiveHost>,
    log_start: usize,
}

impl Rig {
    fn new(root: &Path, auto_followers_delay: Option<f64>, pids: &[(&str, u32)]) -> Self {
        crate::input_listener::set_optional_shortcuts_allowed(true);
        crate::capabilities::game_overlay::project_language("zh-TW");
        let controller = RoomAutomationConfigController::new(root).unwrap();
        let initial = controller.load_or_initialize(None, &[]).unwrap();
        let config = RoomAutomationConfig {
            enabled: true,
            primary_account_id: "main".to_string(),
            follower_account_ids: vec!["follower".to_string()],
            auto_followers_enabled: auto_followers_delay.is_some(),
            auto_followers_delay_secs: auto_followers_delay.unwrap_or(2.0) as _,
            shortcut: "Num+".to_string(),
            ..RoomAutomationConfig::default()
        };
        let snapshot = if initial.config.enabled {
            initial
        } else {
            controller.save(initial.generation, config, &[]).unwrap()
        };
        let host = Arc::new(LiveHost {
            pids: Mutex::new(
                pids.iter()
                    .map(|(account, pid)| (account.to_string(), *pid))
                    .collect(),
            ),
            rooms: AtomicUsize::new(0),
            followers: AtomicUsize::new(0),
            prepared: Mutex::new(String::new()),
            foreground_checked_on: Mutex::new(Vec::new()),
        });
        let manager = RoomAutomationManager::new(
            controller,
            snapshot,
            AccountLeaseManager::default(),
            host.clone(),
            Arc::new(QuietBridge),
        );
        manager.attach_float_button(root);
        manager.start().unwrap();
        Self {
            manager,
            host,
            log_start: hub_log().len(),
        }
    }

    fn enable(&self) {
        let button = self.manager.float_button().unwrap();
        button.save(true, FloatButtonSize::Medium).unwrap();
    }

    fn rooms(&self) -> usize {
        self.host.rooms.load(Ordering::Acquire)
    }

    fn logged(&self, text: &str) -> usize {
        hub_log()[self.log_start..]
            .lines()
            .filter(|line| line.contains(text))
            .count()
    }

    fn phase(&self) -> WorkflowPhase {
        self.manager.get_status().phase
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = self.manager.stop();
    }
}

fn hub_log() -> String {
    static LOG: OnceLock<PathBuf> = OnceLock::new();
    let file = LOG.get_or_init(|| {
        if std::env::var_os("D2RHUB_SMOKE_DATA_DIR").is_none() {
            let directory =
                std::env::temp_dir().join(format!("d2rhub_float_button_{}", std::process::id()));
            std::env::set_var("D2RHUB_SMOKE_DATA_DIR", directory);
        }
        crate::logger::init_logger().unwrap();
        let logs = crate::logger::get_logs_dir().unwrap();
        std::fs::read_dir(logs)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .max_by_key(|path| std::fs::metadata(path).and_then(|it| it.modified()).ok())
            .unwrap()
    });
    std::fs::read_to_string(file).unwrap()
}

// ── Input, observation and reporting ──

pub(crate) fn wait(milliseconds: u64, mut done: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_millis(milliseconds);
    while Instant::now() < deadline {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    done()
}

pub(crate) fn pause(milliseconds: u64) {
    std::thread::sleep(Duration::from_millis(milliseconds));
}

pub(crate) fn mouse(flags: MOUSE_EVENT_FLAGS) {
    unsafe { mouse_event(flags, 0, 0, 0, 0) };
}

pub(crate) fn cursor() -> (i32, i32) {
    let mut point = POINT::default();
    let _ = unsafe { GetCursorPos(&mut point) };
    (point.x, point.y)
}

pub(crate) fn owner_at((x, y): (i32, i32)) -> HWND {
    unsafe { WindowFromPoint(POINT { x, y }) }
}

fn button_window() -> Option<HWND> {
    unsafe { FindWindowW(w!("D2RHubRoomFloatButton"), None) }.ok()
}

fn button_at(point: (i32, i32)) -> bool {
    button_window().is_some_and(|button| owner_at(point) == button)
}

fn button_visible() -> bool {
    button_window().is_some_and(|hwnd| unsafe { IsWindowVisible(hwnd) }.as_bool())
}

/// Left, top, width and height.
fn button_box() -> [i32; 4] {
    let mut rect = RECT::default();
    if let Some(hwnd) = button_window() {
        let _ = unsafe { GetWindowRect(hwnd, &mut rect) };
    }
    [
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    ]
}

fn center([left, top, width, height]: [i32; 4]) -> (i32, i32) {
    (left + width / 2, top + height / 2)
}

/// Text of the visible tip, or nothing while it is hidden.
fn tip() -> String {
    let Ok(hwnd) = (unsafe { FindWindowW(w!("D2RHubRoomFloatButtonTip"), None) }) else {
        return String::new();
    };
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return String::new();
    }
    let mut text = [0u16; 256];
    let length = unsafe { GetWindowTextW(hwnd, &mut text) };
    String::from_utf16_lossy(&text[..length as usize])
}

pub(crate) fn click(point: (i32, i32), down: MOUSE_EVENT_FLAGS, up: MOUSE_EVENT_FLAGS) {
    let _ = unsafe { SetCursorPos(point.0, point.1) };
    pause(40);
    mouse(MOUSEEVENTF_MOVE);
    pause(40);
    mouse(down);
    pause(50);
    mouse(up);
    pause(90);
}

/// Presses the button, or reports that it was not there to press.
fn press(point: (i32, i32)) -> bool {
    let ready = wait(800, || button_at(point));
    if ready {
        click(point, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP);
    }
    ready
}

fn right_click(point: (i32, i32)) -> bool {
    let ready = wait(800, || button_at(point));
    if ready {
        click(point, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP);
    }
    ready
}

fn drag(from: (i32, i32), to: (i32, i32)) {
    let _ = unsafe { SetCursorPos(from.0, from.1) };
    if !wait(800, || button_at(from)) {
        return;
    }
    mouse(MOUSEEVENTF_LEFTDOWN);
    pause(40);
    for step in 1..=12 {
        let along = |a: i32, b: i32| a + (b - a) * step / 12;
        let _ = unsafe { SetCursorPos(along(from.0, to.0), along(from.1, to.1)) };
        pause(12);
    }
    pause(80);
    mouse(MOUSEEVENTF_LEFTUP);
    pause(120);
}

fn near(a: i32, b: f64, tolerance: f64) -> bool {
    (f64::from(a) - b).abs() <= tolerance
}

pub(crate) struct Checks {
    failed: usize,
    cursor: (i32, i32),
    foreground: HWND,
    root: TestDirectory,
}

struct TestDirectory(PathBuf);

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Checks {
    pub(crate) fn begin(title: &str) -> Self {
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        wait_for_idle_user();
        println!("== {title}");
        let root = std::env::temp_dir().join(format!(
            "d2rhub_float_button_live_{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&root).unwrap();
        Self {
            failed: 0,
            cursor: cursor(),
            foreground: unsafe { GetForegroundWindow() },
            root: TestDirectory(root),
        }
    }

    /// Removed again when the checks end.
    pub(crate) fn root(&self) -> PathBuf {
        self.root.0.clone()
    }

    pub(crate) fn check(&mut self, name: &str, passed: bool) {
        println!("{} {name}", if passed { "通過" } else { "失敗" });
        self.failed += usize::from(!passed);
    }

    pub(crate) fn finish(mut self) {
        let failed = std::mem::take(&mut self.failed);
        println!(
            "{}",
            if failed == 0 {
                "全部通過".to_string()
            } else {
                format!("失敗 {failed} 項")
            }
        );
        assert_eq!(failed, 0);
    }
}

impl Drop for Checks {
    fn drop(&mut self) {
        let _ = unsafe { SetCursorPos(self.cursor.0, self.cursor.1) };
        if !self.foreground.is_invalid() {
            let _ = unsafe { SetForegroundWindow(self.foreground) };
        }
    }
}

/// Starts only after three seconds without mouse movement or a held key.
pub(crate) fn wait_for_idle_user() {
    let started = Instant::now();
    let mut quiet_since = Instant::now();
    let mut last = cursor();
    while quiet_since.elapsed() < Duration::from_secs(3) {
        let now = cursor();
        let key = (1..255).any(|key| unsafe { GetAsyncKeyState(key) } < 0);
        if key || (now.0 - last.0).abs() + (now.1 - last.1).abs() > 2 {
            last = now;
            quiet_since = Instant::now();
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "使用者正在操作電腦，先不測"
        );
        pause(30);
    }
}

/// Saves what is on screen around the button when a directory is given.
pub(crate) fn capture(name: &str, [left, top, width, height]: [i32; 4]) {
    let Some(directory) = std::env::var_os("D2RHUB_FLOAT_BUTTON_SHOTS") else {
        return;
    };
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let previous = SelectObject(dc, bitmap);
        let _ = BitBlt(
            dc,
            0,
            0,
            width,
            height,
            screen,
            left,
            top,
            SRCCOPY | CAPTUREBLT,
        );
        SelectObject(dc, previous);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteObject(bitmap);
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
    }
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    let image = image::RgbaImage::from_raw(width as u32, height as u32, pixels).unwrap();
    image
        .save(Path::new(&directory).join(format!("{name}.png")))
        .unwrap();
}

// ── Checks ──

#[test]
#[ignore = "moves the mouse and switches windows"]
fn float_button_live_1_click_and_focus() {
    let mut checks = Checks::begin("點擊與焦點");
    let root = checks.root.0.clone();
    let main = Game::start(&root, "D2R.exe", "main", [200, 100, 1200, 675]);
    let follower = Game::start(&root, "D2R.exe", "follower", [1150, 640, 600, 300]);
    let other = Game::start(&root, "OtherProgram.exe", "other", [1450, 60, 300, 200]);
    let rig = Rig::new(
        &root,
        None,
        &[("main", main.pid()), ("follower", follower.pid())],
    );
    rig.enable();
    main.to_front();

    let spot = main.at_units(100.0, 100.0);
    checks.check("主號在前景時顯示按鈕", wait(1_500, || button_at(spot)));
    let view = {
        let [left, top, ..] = main.client();
        [left, top, 420, 200]
    };
    capture("1-平常", view);
    let (losses, blurs, minimized, clicks) = (
        main.events("activate 0"),
        main.events("killfocus"),
        main.events("size 1"),
        main.events("left"),
    );

    let _ = unsafe { SetCursorPos(spot.0, spot.1) };
    checks.check(
        "滑鼠移上去才顯示說明（自動跟進關閉的文字）",
        tip().is_empty()
            && wait(600, || {
                tip() == "開新房（連按兩下）\n小號要另外按跟房熱鍵\n按右鍵可以移動位置"
            }),
    );
    capture("2-滑鼠移上去", view);
    checks.check(
        "按第一下不會開房",
        press(spot) && rig.logged("第一下") == 1 && rig.rooms() == 0,
    );
    checks.check("等第二下時的說明", tip() == "再按一次就開新房");
    capture("3-等第二下", view);
    checks.check(
        "按第二下只開房一次",
        press(spot) && wait(800, || rig.rooms() == 1) && rig.logged("第二下") == 1,
    );
    checks.check("執行中的說明", tip() == "開新房中…");
    capture("4-執行中", view);
    checks.check(
        "3 秒內再按會忽略",
        press(spot) && rig.logged("已忽略") == 1 && rig.rooms() == 1,
    );
    checks.check(
        "開房由熱鍵的 dispatcher 執行緒執行",
        rig.host
            .foreground_checked_on
            .lock()
            .iter()
            .all(|thread| thread == "room-automation-shortcuts")
            && rig.logged("快捷键动作已启动：start-primary") == 1,
    );
    checks.check(
        "遊戲一直在前景，沒有失去焦點",
        main.is_front() && main.events("activate 0") == losses && main.events("killfocus") == blurs,
    );
    checks.check(
        "遊戲沒有縮小",
        !unsafe { IsIconic(main.hwnd()) }.as_bool() && main.events("size 1") == minimized,
    );
    checks.check("點擊沒有漏到遊戲裡", main.events("left") == clicks);

    let [left, top, size, _] = button_box();
    let beside = (left + size + 5, top + size / 2);
    click(beside, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP);
    checks.check(
        "按鈕旁邊的點擊照樣給遊戲",
        wait(500, || main.events("left") == clicks + 1),
    );
    checks.check("滑鼠移開後說明消失", wait(500, || tip().is_empty()));

    pause(3_000);
    checks.check(
        "開完房停在等待手動跟房",
        rig.phase() == WorkflowPhase::Waiting,
    );
    press(spot);
    pause(1_700);
    press(spot);
    checks.check(
        "隔 1.5 秒以上要重新按兩下",
        rig.logged("第一下") == 3 && rig.rooms() == 1,
    );
    checks.check(
        "自動跟進關閉時，開完房後可以再開下一間",
        press(spot) && wait(800, || rig.rooms() == 2),
    );
    checks.check(
        "按鈕不會自己跟房",
        rig.host.followers.load(Ordering::Acquire) == 0,
    );

    main.set_window(260, 160, None);
    let moved = main.at_units(100.0, 100.0);
    checks.check(
        "視窗移動後按鈕跟著走",
        wait(500, || button_at(moved)) && !button_at(spot),
    );
    follower.to_front();
    pause(300);
    checks.check("小號在前景、沒蓋到時仍顯示", button_at(moved));
    follower.set_window(230, 130, None);
    checks.check("小號蓋到按鈕時隱藏", wait(500, || !button_visible()));
    other.to_front();
    pause(200);
    checks.check("切到其他程式時隱藏", !button_visible());
    main.to_front();
    checks.check("回到主號又顯示", wait(500, || button_at(moved)));
    other.to_front();
    checks.check("再切到其他程式又隱藏", wait(500, || !button_visible()));
    follower.set_window(1150, 640, None);
    follower.to_front();
    checks.check("切回小號又顯示", wait(500, || button_at(moved)));
    main.show(SW_MINIMIZE);
    follower.to_front();
    checks.check("主號縮小時隱藏", wait(500, || !button_visible()));
    main.show(SW_RESTORE);
    main.to_front();
    checks.check("主號還原後又顯示", wait(800, || button_at(moved)));

    follower.to_front();
    drop(main);
    checks.check("主號遊戲關閉後隱藏", wait(1_500, || !button_visible()));
    let hidden = rig.logged("隐藏按钮");
    pause(1_500);
    checks.check("同一個狀態不重複記錄", rig.logged("隐藏按钮") == hidden);
    checks.finish();
}

#[test]
#[ignore = "moves windows and switches the foreground"]
fn float_button_live_2_sizes() {
    let mut checks = Checks::begin("位置與大小");
    let mut slowest = 0;
    for (dpi, mode) in [(-4, "每螢幕 DPI"), (-2, "系統 DPI"), (-1, "不支援 DPI")] {
        let root = checks.root.0.join(format!("dpi{dpi}"));
        std::fs::create_dir_all(&root).unwrap();
        let game = Game::start_as(&root, "D2R.exe", "main", [200, 150, 1200, 675], true, dpi);
        let rig = Rig::new(&root, Some(2.0), &[("main", game.pid())]);
        rig.enable();
        game.to_front();
        wait(1_500, button_visible);
        println!("-- {mode}，視窗 DPI {}", unsafe {
            GetDpiForWindow(game.hwnd())
        });
        let expected = || {
            // A borderless window's outer rectangle is its client area.
            let mut outer = RECT::default();
            unsafe { GetWindowRect(game.hwnd(), &mut outer) }.unwrap();
            let unit = f64::from(outer.bottom - outer.top) / 2160.0;
            let size = (120.0 * unit).round() as i32;
            let offset = (40.0 * unit).round() as i32;
            (
                [outer.left + offset, outer.top + offset, size, size],
                [
                    outer.left,
                    outer.top,
                    outer.right - outer.left,
                    outer.bottom - outer.top,
                ],
            )
        };
        for size in [
            Some([0, 0, 1280, 720]),
            Some([100, 30, 1600, 900]),
            Some([77, 33, 1366, 768]),
            Some([300, 200, 1024, 768]),
            Some([10, 10, 1720, 720]),
            None,
            Some([-300, -200, 1440, 810]),
        ] {
            let started = Instant::now();
            match size {
                Some([left, top, width, height]) => {
                    game.show(SW_RESTORE);
                    game.set_window(left, top, Some((width, height)));
                }
                None => game.show(SW_MAXIMIZE),
            }
            let settled = wait(1_500, || {
                let (want, _) = expected();
                let got = button_box();
                button_visible()
                    && want
                        .iter()
                        .zip(got)
                        .all(|(want, got)| (want - got).abs() <= 1)
            });
            let elapsed = started.elapsed().as_millis();
            slowest = slowest.max(elapsed);
            let (want, window) = expected();
            checks.check(
                &format!(
                    "{}{window:?}，按鈕 {:?}，應為 {want:?}，{elapsed} 毫秒",
                    if size.is_none() { "最大化 " } else { "" },
                    button_box()
                ),
                settled,
            );
        }
        game.set_window(200, 150, Some((1200, 675)));
        wait(1_000, || button_box() == expected().0);
        let [left, top, width, height] = button_box();
        unsafe {
            SetWindowPos(
                button_window().unwrap(),
                None,
                left + 300,
                top + 200,
                width * 2,
                height * 2,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .unwrap();
        checks.check(
            "按鈕被外部移動或放大後會自己歸位",
            button_box() != [left, top, width, height]
                && wait(500, || button_box() == [left, top, width, height]),
        );
    }
    checks.check(
        &format!("都在 0.1 秒左右到位，最慢 {slowest} 毫秒（含移動視窗本身的時間）"),
        slowest <= 150,
    );
    checks.finish();
}

#[test]
#[ignore = "moves the mouse and switches windows"]
fn float_button_live_3_drag_and_pin() {
    let mut checks = Checks::begin("拖放與釘選");
    let root = checks.root.0.clone();
    let main = Game::start(&root, "D2R.exe", "main", [120, 60, 1200, 675]);
    let other = Game::start(&root, "OtherProgram.exe", "other", [1450, 60, 300, 200]);
    let pids = [("main", main.pid())];
    let rig = Rig::new(&root, None, &pids);
    rig.enable();
    main.to_front();
    let spot = main.at_units(100.0, 100.0);
    wait(1_500, || button_at(spot));
    let (losses, clicks, rights) = (
        main.events("activate 0"),
        main.events("left"),
        main.events("right"),
    );
    let start = button_box();

    drag(spot, (spot.0 + 200, spot.1 + 120));
    checks.check(
        "平常拖不動",
        button_box() == start && rig.logged("第一下") == 0,
    );
    checks.check(
        "按右鍵進入移動模式",
        right_click(spot)
            && rig.logged("进入移动模式") == 1
            && tip() == "拖到想要的位置\n再按一次右鍵釘選",
    );
    let _ = unsafe { SetCursorPos(spot.0 + 400, spot.1 + 300) };
    pause(300);
    checks.check(
        "滑鼠移開後說明仍顯示",
        tip() == "拖到想要的位置\n再按一次右鍵釘選",
    );
    let [left, top, ..] = main.client();
    capture("5-移動模式", [left, top, 420, 200]);
    press(spot);
    press(spot);
    checks.check(
        "移動模式按左鍵不會開房",
        rig.logged("第一下") == 0 && rig.rooms() == 0,
    );
    let target = (spot.0 + 240, spot.1 + 160);
    drag(spot, target);
    let dropped = button_box();
    checks.check(
        "拖到哪就在哪",
        [dropped[0] - start[0], dropped[1] - start[1]] == [240, 160] && !button_at(spot),
    );
    checks.check(
        "再按右鍵釘選",
        right_click(target) && rig.logged("已固定位置") == 1,
    );
    drag(target, (target.0 + 150, target.1));
    checks.check("釘選後拖不動", button_box() == dropped);
    press(target);
    checks.check(
        "在新位置連按兩下可以開房",
        press(target) && wait(800, || rig.rooms() == 1),
    );

    // Pinned in the left third: distances from the top-left corner scale.
    let [left, top, ..] = main.client();
    let unit = main.unit();
    let pinned = (
        f64::from(dropped[0] - left) / unit,
        f64::from(dropped[1] - top) / unit,
    );
    for (width, height) in [(1600, 900), (900, 560)] {
        main.set_window(60, 40, Some((width, height)));
        pause(200);
        let [left, top, ..] = main.client();
        let unit = main.unit();
        let got = button_box();
        checks.check(
            &format!("視窗改成 {width}x{height} 後位置與大小都對"),
            near(got[0], f64::from(left) + pinned.0 * unit, 1.0)
                && near(got[1], f64::from(top) + pinned.1 * unit, 1.0)
                && near(got[2], 120.0 * unit, 1.0),
        );
    }

    // Pinned in the right third: the distance to the right edge is kept.
    main.set_window(60, 40, Some((1200, 700)));
    pause(200);
    let from = center(button_box());
    let [left, top, width, height] = main.client();
    right_click(from);
    let right_side = (left + width - 100, top + 200);
    drag(from, right_side);
    right_click(right_side);
    let gap = |game: &Game| {
        let [left, _, width, _] = game.client();
        let [x, _, size, _] = button_box();
        f64::from(left + width - x - size) / game.unit()
    };
    let before = gap(&main);
    main.set_window(60, 40, Some((1700, 700)));
    pause(200);
    checks.check(
        "釘在右側時，視窗變寬仍貼著右側",
        (gap(&main) - before).abs() <= 3.0 && button_box()[0] > left + width - 100,
    );
    let _ = height;

    let from = center(button_box());
    right_click(from);
    let [left, top, width, height] = main.client();
    drag(from, (left + width + 300, top + height + 200));
    let [x, y, size, _] = button_box();
    checks.check(
        "拖到視窗外會停在邊緣",
        [x + size, y + size] == [left + width, top + height],
    );
    checks.check("說明放不下時改放上面並往左移", {
        let mut rect = RECT::default();
        let shown = unsafe { FindWindowW(w!("D2RHubRoomFloatButtonTip"), None) }
            .is_ok_and(|hwnd| unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok());
        shown && rect.right <= left + width && rect.bottom <= y && rect.top >= top
    });
    capture(
        "6-移動到角落",
        [left + width - 420, top + height - 200, 420, 200],
    );
    let middle = (left + width / 2, top + height / 2);
    drag((left + width - 20, top + height - 20), middle);
    right_click(middle);
    let centered = button_box();
    checks.check(
        "可以拖回中間並釘選",
        button_at(middle) && rig.logged("已固定位置") == 3,
    );
    checks.check(
        "過程中遊戲一直在前景，沒有縮小",
        main.is_front()
            && main.events("activate 0") == losses
            && !unsafe { IsIconic(main.hwnd()) }.as_bool(),
    );
    checks.check(
        "左右鍵都沒有漏到遊戲裡",
        main.events("left") == clicks && main.events("right") == rights,
    );

    drop(rig);
    checks.check("模組停止後視窗消失", button_window().is_none());
    let rig = Rig::new(&root, None, &pids);
    checks.check(
        "重新啟動後記得開關和位置",
        wait(1_500, button_visible) && button_box() == centered,
    );

    right_click(middle);
    other.to_front();
    checks.check(
        "移動模式中切到其他程式會直接釘選",
        wait(500, || rig.logged("已固定位置（按钮需要隐藏）") == 1) && !button_visible(),
    );
    main.to_front();
    let mut pinned_by_itself = false;
    for _ in 0..3 {
        let [left, top, _, height] = main.client();
        let at = center(button_box());
        if !right_click(at) {
            continue;
        }
        let away = (left + 30, top + height - 30);
        let _ = unsafe { SetCursorPos(away.0, away.1) };
        pause(14_000);
        let early = rig.logged("15 秒没有操作");
        pinned_by_itself = early == 0
            && wait(2_500, || rig.logged("15 秒没有操作") == 1)
            && wait(300, || tip().is_empty());
        // Someone else moving the mouse resets the idle time: start over.
        if pinned_by_itself || (cursor() == away && center(button_box()) == at) {
            break;
        }
        println!("有人動了滑鼠，重測這一項");
        wait_for_idle_user();
        main.to_front();
    }
    checks.check("15 秒沒有動作會自動釘選", pinned_by_itself);
    checks.finish();
}

#[test]
#[ignore = "moves the mouse and switches windows"]
fn float_button_live_4_settings_and_workflow() {
    let mut checks = Checks::begin("開關、模組與執行狀態");
    let root = checks.root.0.clone();
    let main = Game::start(&root, "D2R.exe", "main", [200, 100, 1200, 675]);
    let follower = Game::start(&root, "D2R.exe", "follower", [1150, 640, 600, 300]);
    let rig = Rig::new(
        &root,
        Some(6.0),
        &[("main", main.pid()), ("follower", follower.pid())],
    );
    let button = rig.manager.float_button().unwrap();
    main.to_front();
    pause(300);
    checks.check(
        "預設關閉，沒有視窗也沒有執行緒",
        !button.settings().enabled && button_window().is_none() && !button.is_active(),
    );
    rig.enable();
    let spot = main.at_units(100.0, 100.0);
    checks.check("打開開關後立即出現", wait(1_000, || button_at(spot)));

    let thread = unsafe { GetWindowThreadProcessId(button_window().unwrap(), None) };
    checks.check("按鈕視窗屬於 Hub 自己的程序", {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(button_window().unwrap(), Some(&mut pid)) };
        pid == unsafe { GetCurrentProcessId() }
    });
    button.save(false, FloatButtonSize::Medium).unwrap();
    checks.check(
        "關閉開關後視窗與執行緒都消失",
        button_window().is_none() && !button.is_active() && thread_ended(thread),
    );
    button.save(true, FloatButtonSize::Large).unwrap();
    checks.check(
        "再打開又出現，大小改成 150 單位",
        wait(1_000, || {
            button_visible() && near(button_box()[2], 150.0 * main.unit(), 1.0)
        }),
    );
    button.save(true, FloatButtonSize::Small).unwrap();
    checks.check(
        "執行中改成 90 單位立即生效",
        wait(300, || near(button_box()[2], 90.0 * main.unit(), 1.0)),
    );
    button.save(true, FloatButtonSize::Medium).unwrap();
    wait(300, || near(button_box()[2], 120.0 * main.unit(), 1.0));
    let home = button_box();

    let thread = unsafe { GetWindowThreadProcessId(button_window().unwrap(), None) };
    rig.manager.stop().unwrap();
    checks.check(
        "模組停用後視窗與執行緒都消失",
        button_window().is_none() && !button.is_active() && thread_ended(thread),
    );
    rig.manager.start().unwrap();
    checks.check("模組再啟用又出現", wait(1_000, || button_box() == home));

    right_click(spot);
    let away = (spot.0 + 300, spot.1 + 200);
    drag(spot, away);
    right_click(away);
    let moved = button_box() != home;
    button.reset_position().unwrap();
    checks.check(
        "恢復預設位置立即生效",
        moved && wait(300, || button_box() == home),
    );

    let _ = unsafe { SetCursorPos(spot.0, spot.1) };
    checks.check(
        "自動跟進開啟時的說明",
        wait(600, || {
            tip() == "開新房（連按兩下）\n小號會自動跟進來\n按右鍵可以移動位置"
        }),
    );
    crate::input_listener::set_optional_shortcuts_allowed(false);
    press(spot);
    press(spot);
    pause(200);
    checks.check(
        "熱鍵被停用時，按鈕也不會開房，並記下原因",
        rig.rooms() == 0 && rig.logged("第二下，没有执行开房") == 1,
    );
    crate::input_listener::set_optional_shortcuts_allowed(true);
    pause(3_100);
    press(spot);
    checks.check("按兩下開房", press(spot) && wait(800, || rig.rooms() == 1));
    pause(3_300);
    checks.check(
        "超過 3 秒、流程還在進行時仍顯示執行中",
        rig.phase() == WorkflowPhase::Waiting && tip() == "開新房中…",
    );
    checks.check(
        "流程進行中再按會忽略",
        press(spot) && rig.logged("跟房流程还在进行") == 1 && rig.rooms() == 1,
    );
    checks.check(
        "小號自動跟進後流程完成",
        wait(5_000, || rig.phase() == WorkflowPhase::Complete)
            && rig.host.followers.load(Ordering::Acquire) == 1,
    );
    checks.check(
        "完成後說明恢復平常",
        wait(500, || tip().starts_with("開新房（連按兩下）")),
    );
    let log = hub_log();
    let own = log
        .lines()
        .filter(|line| line.contains("[RoomFloatButton]"))
        .collect::<Vec<_>>();
    checks.check(
        "按鈕的記錄不含帳號代號",
        !own.is_empty() && !own.iter().any(|line| line.contains("follower")),
    );
    checks.finish();
}

fn thread_ended(id: u32) -> bool {
    unsafe {
        let Ok(thread) = OpenThread(THREAD_SYNCHRONIZE, false, id) else {
            return true;
        };
        let ended = WaitForSingleObject(thread, 1_000) == WAIT_OBJECT_0;
        let _ = CloseHandle(thread);
        ended
    }
}

/// Only watches: whoever runs it changes the Windows display scale meanwhile.
#[test]
#[ignore = "needs D2RHUB_FLOAT_BUTTON_SCALING and someone changing the display scale"]
fn float_button_watch_display_scale() {
    if std::env::var_os("D2RHUB_FLOAT_BUTTON_SCALING").is_none() {
        return;
    }
    let mut checks = Checks::begin("改變縮放比例");
    let root = checks.root.0.clone();
    let game = Game::start_as(&root, "D2R.exe", "main", [200, 150, 1200, 675], true, -4);
    let rig = Rig::new(&root, None, &[("main", game.pid())]);
    rig.enable();
    game.to_front();
    let settled = || {
        let [left, top, _, height] = game.client();
        let unit = f64::from(height) / 2160.0;
        let got = button_box();
        button_visible()
            && near(got[0], f64::from(left) + 40.0 * unit, 1.0)
            && near(got[1], f64::from(top) + 40.0 * unit, 1.0)
            && near(got[2], 120.0 * unit, 1.0)
            && near(got[3], 120.0 * unit, 1.0)
    };
    let scale = || unsafe { GetDpiForWindow(game.hwnd()) } * 100 / 96;
    let mut current = scale();
    checks.check(&format!("開始時 {current}%"), wait(1_500, settled));
    println!("READY");
    for step in ["改成另一個值", "改回來"] {
        let changed = wait(60_000, || scale() != current);
        current = scale();
        // Other windows may come forward while the display settles.
        pause(1_500);
        game.to_front();
        checks.check(
            &format!(
                "{step}後 {current}%，視窗 {:?}，按鈕 {:?}",
                game.client(),
                button_box()
            ),
            changed && wait(1_500, settled),
        );
    }
    checks.finish();
}

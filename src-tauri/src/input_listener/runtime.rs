//! Passive input for the desktop pet and the skill timers, modeled on rdev's
//! shared keyboard/mouse listener. Both hooks share one message thread and
//! always pass input onward.
//!
//! What was pressed only ever goes to the window of the skill timers, in one
//! posted message; it is neither stored nor logged.
use super::*;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicIsize, AtomicU32};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::Duration;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_MBUTTON, VK_MENU, VK_SHIFT, VK_XBUTTON1, VK_XBUTTON2,
};
use windows::Win32::UI::WindowsAndMessaging::*;

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
}

const TIMEOUT: Duration = Duration::from_secs(3);
static INITIALIZED: AtomicBool = AtomicBool::new(false);
static QUEUED: AtomicBool = AtomicBool::new(false);
static DIRTY: AtomicBool = AtomicBool::new(false);
static WORKER: Mutex<Option<PetListener>> = Mutex::new(None);
static EVENT_TX: Mutex<Option<mpsc::SyncSender<&'static str>>> = Mutex::new(None);

thread_local! {
    // Each listener thread starts fresh when the pet input service restarts.
    static PRESSED_KEYS: RefCell<[bool; 256]> = const { RefCell::new([false; 256]) };
    /// Fine wheels report parts of a notch.
    static WHEEL: Cell<i32> = const { Cell::new(0) };
}

/// The window that is told about keys, or 0.
static KEY_WINDOW: AtomicIsize = AtomicIsize::new(0);

pub(crate) const KEY_MESSAGE: u32 = WM_APP + 1;
const WHEEL_UP: u16 = 0x100;
const WHEEL_DOWN: u16 = 0x101;

/// A key, mouse button or notch of the wheel, packed into one message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct KeyMessage {
    /// A virtual key code, or 0x100 and 0x101 for the wheel.
    pub code: u16,
    /// 1 Ctrl, 2 Shift, 4 Alt.
    pub modifiers: u8,
    pub down: bool,
    /// The window that was in front.
    pub foreground: HWND,
}

impl KeyMessage {
    pub(crate) fn unpack(wparam: WPARAM, lparam: LPARAM) -> Self {
        Self {
            code: wparam.0 as u16,
            modifiers: (wparam.0 >> 16) as u8,
            down: wparam.0 >> 24 & 1 != 0,
            foreground: HWND(lparam.0 as *mut _),
        }
    }

    pub(crate) fn pack(&self) -> (WPARAM, LPARAM) {
        let packed = usize::from(self.code)
            | usize::from(self.modifiers) << 16
            | usize::from(self.down) << 24;
        (WPARAM(packed), LPARAM(self.foreground.0 as isize))
    }
}

/// Starts telling this window about keys, or stops telling anybody.
pub(crate) fn set_key_window(window: Option<HWND>) {
    let window = window.map_or(0, |window| window.0 as isize);
    KEY_WINDOW.store(window, Ordering::Release);
    request_refresh();
}

fn tell_key_window(code: u16, down: bool) {
    let window = KEY_WINDOW.load(Ordering::Acquire);
    if window == 0 {
        return;
    }
    unsafe {
        let mut modifiers = 0;
        for (key, flag) in [(VK_CONTROL, 1), (VK_SHIFT, 2), (VK_MENU, 4)] {
            if GetAsyncKeyState(i32::from(key.0)) < 0 {
                modifiers |= flag;
            }
        }
        let message = KeyMessage {
            code,
            modifiers,
            down,
            foreground: GetForegroundWindow(),
        };
        let (wparam, lparam) = message.pack();
        let _ = PostMessageW(HWND(window as *mut _), KEY_MESSAGE, wparam, lparam);
    }
}

/// Whole notches; what is left of one waits for the next event.
fn tell_wheel(delta: i32) {
    let mut turned = WHEEL.get();
    if turned.signum() != delta.signum() {
        turned = 0;
    }
    turned += delta;
    while turned.abs() >= WHEEL_DELTA as i32 {
        let up = turned > 0;
        tell_key_window(if up { WHEEL_UP } else { WHEEL_DOWN }, true);
        turned -= WHEEL_DELTA as i32 * turned.signum();
    }
    WHEEL.set(turned);
}

struct PetListener {
    thread_id: Arc<AtomicU32>,
    cancelled: Arc<AtomicBool>,
    done: mpsc::Receiver<()>,
    handle: JoinHandle<()>,
    events: JoinHandle<()>,
    stopping: bool,
}
struct Hook(HHOOK);
impl Drop for Hook {
    fn drop(&mut self) {
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}
struct Completion(mpsc::SyncSender<()>);
impl Drop for Completion {
    fn drop(&mut self) {
        // End the forwarder even if the native message loop exits unexpectedly.
        if let Ok(mut sender) = EVENT_TX.lock() {
            sender.take();
        }
        let _ = self.0.send(());
    }
}

fn needed() -> bool {
    pet_needed() || (INITIALIZED.load(Ordering::Acquire) && KEY_WINDOW.load(Ordering::Acquire) != 0)
}

fn pet_needed() -> bool {
    INITIALIZED.load(Ordering::Acquire)
        && BONGO_CAT_INPUT_ENABLED.load(Ordering::Acquire)
        && BONGO_CAT_INPUT_VISIBLE.load(Ordering::Acquire)
        && OPTIONAL_SHORTCUTS_ALLOWED.load(Ordering::Acquire)
}

fn emit(event: &'static str) {
    if !pet_needed() {
        return;
    }
    if let Ok(sender) = EVENT_TX.try_lock() {
        if let Some(sender) = sender.as_ref() {
            let _ = sender.try_send(event);
        }
    }
}

unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = wparam.0 as u32;
    if code >= 0 && matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP) {
        #[cfg(test)]
        let _timed = Timed::new();
        note_key(message, &*(lparam.0 as *const KBDLLHOOKSTRUCT));
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

fn note_key(message: u32, event: &KBDLLHOOKSTRUCT) {
    if event.dwExtraInfo == crate::infrastructure::physical_input::INPUT_TAG {
        return;
    }
    let is_down = matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN);
    let first_press = PRESSED_KEYS.with(|keys| {
        let mut keys = keys.borrow_mut();
        let Some(pressed) = keys.get_mut(event.vkCode as usize) else {
            return false;
        };
        let first_press = is_down && !*pressed;
        *pressed = is_down;
        first_press
    });
    if first_press {
        emit("Keyboard");
    }
    tell_key_window(event.vkCode as u16, is_down);
}

unsafe extern "system" fn mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = wparam.0 as u32;
    // By far the most events are moves, and nobody needs them.
    if code >= 0 && message != WM_MOUSEMOVE {
        #[cfg(test)]
        let _timed = Timed::new();
        note_mouse(message, &*(lparam.0 as *const MSLLHOOKSTRUCT));
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

fn note_mouse(message: u32, event: &MSLLHOOKSTRUCT) {
    if event.dwExtraInfo == crate::infrastructure::physical_input::INPUT_TAG {
        return;
    }
    let high = (event.mouseData >> 16) as u16;
    let side = if high == XBUTTON1 {
        VK_XBUTTON1
    } else {
        VK_XBUTTON2
    };
    match message {
        WM_LBUTTONDOWN => emit("MouseLeft"),
        WM_RBUTTONDOWN => emit("MouseRight"),
        WM_MBUTTONDOWN | WM_MBUTTONUP => {
            tell_key_window(VK_MBUTTON.0, message == WM_MBUTTONDOWN);
        }
        WM_XBUTTONDOWN | WM_XBUTTONUP => {
            tell_key_window(side.0, message == WM_XBUTTONDOWN);
        }
        WM_MOUSEWHEEL => tell_wheel(i32::from(high as i16)),
        _ => {}
    }
}

/// For the checks with real input: how long the hooks held an event.
#[cfg(test)]
static HELD: Mutex<Vec<Duration>> = Mutex::new(Vec::new());

#[cfg(test)]
struct Timed(std::time::Instant);

#[cfg(test)]
impl Timed {
    fn new() -> Self {
        Self(std::time::Instant::now())
    }
}

#[cfg(test)]
impl Drop for Timed {
    fn drop(&mut self) {
        let took = self.0.elapsed();
        if let Ok(mut held) = HELD.lock() {
            held.push(took);
        }
    }
}

#[cfg(test)]
pub(crate) fn take_held_times() -> Vec<Duration> {
    std::mem::take(&mut HELD.lock().unwrap())
}

#[cfg(test)]
pub(crate) fn is_listening() -> bool {
    let worker = WORKER.lock().unwrap();
    worker
        .as_ref()
        .is_some_and(|worker| !worker.handle.is_finished())
}

pub(crate) fn initialize() {
    INITIALIZED.store(true, Ordering::Release);
    request_refresh();
}
pub(super) fn request_refresh() {
    if !INITIALIZED.load(Ordering::Acquire) {
        return;
    }
    DIRTY.store(true, Ordering::Release);
    if QUEUED.swap(true, Ordering::AcqRel) {
        return;
    }
    tauri::async_runtime::spawn_blocking(|| {
        loop {
            DIRTY.store(false, Ordering::Release);
            if let Err(error) = reconcile() {
                crate::logger::log_msg("ERROR", "PetInput", &error);
            }
            if !DIRTY.load(Ordering::Acquire) {
                break;
            }
        }
        QUEUED.store(false, Ordering::Release);
        if DIRTY.load(Ordering::Acquire) {
            request_refresh();
        }
    });
}

fn reconcile() -> Result<(), String> {
    let mut slot = WORKER.lock().map_err(|_| "桌宠输入服务状态不可用")?;
    if slot
        .as_ref()
        .is_some_and(|worker| needed() && !worker.stopping && !worker.handle.is_finished())
    {
        return Ok(());
    }
    if let Some(worker) = slot.as_mut() {
        EVENT_TX.lock().map_err(|_| "桌宠事件队列不可用")?.take();
        worker.stopping = true;
        worker.cancelled.store(true, Ordering::Release);
        if !worker.handle.is_finished() {
            let id = worker.thread_id.load(Ordering::Acquire);
            if id != 0 {
                unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) }
                    .map_err(|error| format!("停止桌宠监听失败：{error}"))?;
            }
            if matches!(
                worker.done.recv_timeout(TIMEOUT),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                return Err("桌宠输入监听尚未停止，已保留线程所有权".into());
            }
        }
    }
    if let Some(worker) = slot.take() {
        let _ = worker.handle.join();
        let _ = worker.events.join();
    }
    if !needed() {
        return Ok(());
    }
    let app = APP_HANDLE.lock().ok().and_then(|app| app.clone());
    let (sender, receiver) = mpsc::sync_channel(64);
    let events = std::thread::Builder::new()
        .name("pet-input-events".into())
        .spawn(move || {
            while let Ok(event) = receiver.recv() {
                crate::capabilities::pet_activity::note_input(pet_needed);
                if let Some(app) = &app {
                    let _ = app.emit("global-input-event", event);
                }
            }
        })
        .map_err(|error| format!("启动桌宠事件转发失败：{error}"))?;
    *EVENT_TX.lock().map_err(|_| "桌宠事件队列不可用")? = Some(sender);
    let thread_id = Arc::new(AtomicU32::new(0));
    let cancelled = Arc::new(AtomicBool::new(false));
    let (done_tx, done) = mpsc::sync_channel(1);
    let (ready_tx, ready) = mpsc::sync_channel(1);
    let id = thread_id.clone();
    let stop = cancelled.clone();
    let handle = std::thread::Builder::new()
        .name("pet-input-listener".into())
        .spawn(move || {
            let _done = Completion(done_tx);
            let mut msg = MSG::default();
            unsafe {
                let _ = PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_NOREMOVE);
            }
            id.store(unsafe { GetCurrentThreadId() }, Ordering::Release);
            if stop.load(Ordering::Acquire) {
                return;
            }
            let install = || -> Result<(Hook, Hook), String> {
                let keyboard = Hook(
                    unsafe {
                        SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), HINSTANCE::default(), 0)
                    }
                    .map_err(|error| format!("安装键盘监听失败：{error}"))?,
                );
                let mouse = Hook(
                    unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), HINSTANCE::default(), 0) }
                        .map_err(|error| format!("安装鼠标监听失败：{error}"))?,
                );
                Ok((keyboard, mouse))
            };
            let _hooks = match install() {
                Ok(hooks) => hooks,
                Err(error) => {
                    let _ = ready_tx.send(Err(error));
                    return;
                }
            };
            if stop.load(Ordering::Acquire) || ready_tx.send(Ok(())).is_err() {
                return;
            }
            while unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0) }.0 > 0 {
                if stop.load(Ordering::Acquire) {
                    break;
                }
                unsafe {
                    let _ = TranslateMessage(&msg);
                    let _ = DispatchMessageW(&msg);
                }
            }
        });
    let handle = match handle {
        Ok(handle) => handle,
        Err(error) => {
            EVENT_TX.lock().map_err(|_| "桌宠事件队列不可用")?.take();
            let _ = events.join();
            return Err(format!("启动桌宠输入监听失败：{error}"));
        }
    };
    *slot = Some(PetListener {
        thread_id,
        cancelled,
        done,
        handle,
        events,
        stopping: false,
    });
    match ready.recv_timeout(TIMEOUT) {
        Ok(Ok(())) => Ok(()),
        result => {
            if let Some(worker) = slot.as_mut() {
                worker.stopping = true;
                worker.cancelled.store(true, Ordering::Release);
                let _ = unsafe {
                    PostThreadMessageW(
                        worker.thread_id.load(Ordering::Acquire),
                        WM_QUIT,
                        WPARAM(0),
                        LPARAM(0),
                    )
                };
            }
            EVENT_TX.lock().map_err(|_| "桌宠事件队列不可用")?.take();
            match result {
                Ok(Err(error)) => Err(error),
                _ => Err("桌宠输入监听启动超时".into()),
            }
        }
    }
}

pub(super) fn shutdown() {
    INITIALIZED.store(false, Ordering::Release);
    if let Err(error) = reconcile() {
        crate::logger::log_msg("ERROR", "PetInput", &error);
    }
}

//! Checks of the skill timers with the real keyboard, mouse and foreground
//! window on stand-in games. They take over both for about a minute, so they
//! never run by default:
//!
//! `cargo test --lib skill_timer_live -- --ignored --test-threads=1 --nocapture`

use super::sound::{Player, Reminder};
use super::window::{with_panel, PanelWindow};
use super::{SkillTimer, SkillTimerHost};
use crate::capabilities::game_overlay::geometry::Rect;
use crate::capabilities::game_overlay::project_language;
use crate::capabilities::room_automation_runtime::float_button_live_tests::{
    capture, click, mouse, owner_at, pause, wait, Checks, Game,
};
use crate::input_listener;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{BOOL, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, CAPTUREBLT, DIB_RGB_COLORS, HBITMAP,
    HDC, SRCCOPY,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, mouse_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSE_EVENT_FLAGS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, FindWindowW, IsWindowVisible, SendMessageW, SetCursorPos, SetWindowLongPtrW,
    GWLP_WNDPROC, WM_APP, WNDPROC,
};

const SHIFT: u8 = 0x10;
const CTRL: u8 = 0x11;
const ALT: u8 = 0x12;
const PAGE_DOWN: u8 = 0x22;
const F9: u8 = 0x78;
const F10: u8 = 0x79;
const F11: u8 = 0x7A;

#[derive(Clone, Default)]
struct Host(Arc<Mutex<Vec<(&'static str, u32)>>>);

impl SkillTimerHost for Host {
    fn changed(&self) {}
    fn account_of(&self, pid: u32) -> Option<String> {
        let started = self.0.lock();
        let found = started.iter().find(|(_, known)| *known == pid);
        found.map(|(account, _)| account.to_string())
    }
    fn process_of(&self, account: &str) -> Option<u32> {
        let started = self.0.lock();
        let found = started.iter().find(|(known, _)| *known == account);
        found.map(|(_, pid)| *pid)
    }
    fn title_of(&self, _: &str) -> Option<String> {
        None
    }
    fn main_account(&self) -> Option<String> {
        Some("A".to_string())
    }
    fn play(&self, _: &mut Player, _: &str, _: Reminder) {}
}

// ── Questions to the panel, answered on its own thread ──

const ASK: u32 = WM_APP + 900;
type Question = Box<dyn FnOnce(&mut PanelWindow) + Send>;
static QUESTION: Mutex<Option<Question>> = Mutex::new(None);
static ANSWERING: AtomicIsize = AtomicIsize::new(0);
static ORIGINAL: AtomicIsize = AtomicIsize::new(0);

unsafe extern "system" fn answer(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == ASK {
        if let Some(question) = QUESTION.lock().take() {
            with_panel(question);
        }
        return LRESULT(0);
    }
    let original: WNDPROC = std::mem::transmute(ORIGINAL.load(Ordering::Acquire));
    CallWindowProcW(original, hwnd, message, w, l)
}

fn panel() -> Option<HWND> {
    unsafe { FindWindowW(w!("D2RHubSkillTimer"), None) }.ok()
}

fn ask<T: Send + 'static>(question: impl FnOnce(&mut PanelWindow) -> T + Send + 'static) -> T {
    let hwnd = panel().expect("there is no panel");
    if ANSWERING.swap(hwnd.0 as isize, Ordering::AcqRel) != hwnd.0 as isize {
        let own = answer as *const () as isize;
        let original = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, own) };
        ORIGINAL.store(original, Ordering::Release);
    }
    let result = Arc::new(Mutex::new(None));
    let filled = result.clone();
    *QUESTION.lock() = Some(Box::new(move |panel| {
        *filled.lock() = Some(question(panel));
    }));
    unsafe { SendMessageW(hwnd, ASK, None, None) };
    let answered = result.lock().take();
    answered.expect("the panel did not answer")
}

fn left(account: &'static str, skill: &'static str) -> Option<i64> {
    ask(move |panel| panel.left(account, skill))
}

fn place() -> Rect {
    ask(|panel| panel.probe().shown).unwrap_or(Rect {
        left: 0,
        top: 0,
        width: 0,
        height: 0,
    })
}

fn is_moving() -> bool {
    ask(|panel| panel.probe().moving)
}

fn profile() -> String {
    ask(|panel| panel.probe().shown_for)
        .map(|shown| shown.profile)
        .unwrap_or_default()
}

fn is_shown() -> bool {
    panel().is_some_and(|panel| unsafe { IsWindowVisible(panel) }.as_bool())
}

// ── The whole feature with real hooks ──

struct Rig {
    timer: SkillTimer,
}

fn profiles() -> Value {
    json!([
        {"id": "a", "name": "A", "class": "sor", "skills": [
            {"id": "f9", "skill": 155, "key": "F9", "seconds": 300},
            {"id": "f10", "skill": 149, "key": "F10", "seconds": 220},
            {"id": "shift", "skill": 58, "key": "Shift+F11", "seconds": 180},
            {"id": "middle", "skill": 57, "key": "Middle", "seconds": 120},
            {"id": "wheel", "skill": 50, "key": "WheelUp", "seconds": 90},
            {"id": "side", "skill": 40, "key": "X1", "key2": "F8", "seconds": 60},
        ]},
        {"id": "b", "name": "B", "class": "ass", "skills": [
            {"id": "fade", "skill": 258, "key": "F9", "seconds": 60},
        ]},
    ])
}

impl Rig {
    fn new(root: &Path, games: Vec<(&'static str, u32)>) -> Self {
        project_language("zh-TW");
        input_listener::initialize();
        let host = Host::default();
        // Known from the first beat on: the panel remembers what it was told.
        *host.0.lock() = games;
        let timer = SkillTimer::open(root, Box::new(host));
        let rig = Self { timer };
        rig.change(json!({"enabled": true, "profiles": profiles()}));
        rig.timer.activate();
        assert!(wait(3_000, || {
            panel().is_some() && input_listener::is_listening()
        }));
        rig
    }

    fn change(&self, value: Value) {
        self.timer.change(value.as_object().unwrap()).unwrap();
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.timer.shut_down();
        ANSWERING.store(0, Ordering::Release);
        input_listener::shutdown();
        project_language("zh-CN");
    }
}

// ── Real input, only while a stand-in window is in front ──

fn key(on: &Game, code: u8, up: bool) {
    assert!(on.is_front(), "the stand-in window is not in front");
    let flags = if up {
        KEYEVENTF_KEYUP
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    unsafe { keybd_event(code, 0, flags, 0) };
}

fn press(on: &Game, code: u8) {
    key(on, code, false);
    pause(30);
    key(on, code, true);
    pause(60);
}

/// Holds keys while something is done. They are let go even if it panics.
struct Held(Vec<u8>);

impl Held {
    fn new(on: &Game, keys: &[u8]) -> Self {
        for held in keys {
            key(on, *held, false);
        }
        pause(120);
        Self(keys.to_vec())
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        for held in self.0.iter().rev() {
            unsafe { keybd_event(*held, 0, KEYEVENTF_KEYUP, 0) };
        }
        pause(60);
    }
}

fn button(on: &Game, flags: MOUSE_EVENT_FLAGS, data: i32) {
    assert!(on.is_front(), "the stand-in window is not in front");
    unsafe { mouse_event(flags, 0, 0, data, 0) };
    pause(30);
}

fn point_at((left, top): (i32, i32)) {
    let _ = unsafe { SetCursorPos(left, top) };
    pause(100);
}

/// A free spot of the game, away from the panel.
fn free_spot(game: &Game) -> (i32, i32) {
    let [left, top, width, _] = game.client();
    (left + width - 300, top + 300)
}

fn middle() -> (i32, i32) {
    let place = place();
    (place.left + place.width / 2, place.top + place.height / 2)
}

/// Of 50 points over the whole panel: how many are its own, and the game's.
fn hits(game: &Game) -> (usize, usize) {
    let place = place();
    let panel = panel().unwrap_or_default();
    let (mut own, mut below) = (0, 0);
    for row in 0..5 {
        for column in 0..10 {
            let owner = owner_at((
                place.left + 3 + column * (place.width - 6) / 9,
                place.top + 3 + row * (place.height - 6) / 4,
            ));
            own += usize::from(owner == panel);
            below += usize::from(owner == game.hwnd());
        }
    }
    (own, below)
}

const THROUGH: (usize, usize) = (0, 50);
const SOLID: (usize, usize) = (50, 0);

fn around(place: &Rect) -> [i32; 4] {
    [
        place.left - 60,
        (place.top - 100).max(0),
        place.width + 120,
        place.height + 200,
    ]
}

/// Clicks and focus as the game noticed them.
fn noticed(game: &Game) -> [usize; 5] {
    ["left", "right", "middle", "killfocus", "size 1"].map(|name| game.events(name))
}

#[link(name = "kernel32")]
extern "system" {
    fn QueryProcessCycleTime(process: HANDLE, cycles: *mut u64) -> BOOL;
    fn QueryThreadCycleTime(thread: HANDLE, cycles: *mut u64) -> BOOL;
}

/// The share of one processor core this process uses in ten seconds.
///
/// Counted in cycles: the times Windows tells are sampled on its clock and
/// miss whatever works right after a tick (0.3 % instead of 4 %).
fn processor_share() -> f64 {
    let process = || {
        let mut cycles = 0;
        unsafe { QueryProcessCycleTime(GetCurrentProcess(), &mut cycles) }
            .ok()
            .unwrap();
        cycles as f64
    };
    let thread = || {
        let mut cycles = 0;
        unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) }
            .ok()
            .unwrap();
        cycles as f64
    };
    let (before, started) = (thread(), Instant::now());
    while started.elapsed() < Duration::from_millis(200) {}
    let whole_core = (thread() - before) / started.elapsed().as_secs_f64();
    pause(300);
    let (before, started) = (process(), Instant::now());
    pause(10_000);
    (process() - before) / started.elapsed().as_secs_f64() / whole_core * 100.0
}

const BURST: [u8; 5] = [b'Q', b'W', b'E', F9, F10];

/// Letters and notches in quick succession: what the game should notice.
fn burst_events() -> Vec<String> {
    let mut events = Vec::new();
    for round in 0..60 {
        let code = BURST[round % BURST.len()];
        events.push(format!("down {code:02X}"));
        events.push(format!("up {code:02X}"));
        if round % 3 == 0 {
            events.push("wheel".to_string());
            events.push(format!(
                "turned {}",
                if round % 2 == 0 { 120 } else { -120 }
            ));
        }
    }
    events
}

/// Sends them a millisecond apart, far faster than hands. Returns what the
/// game noticed.
///
/// Without any gap Windows itself may swap a notch and the next key as soon as
/// any program listens to the mouse, even with a hook that does nothing
/// (measured 2026-12-28; from one millisecond on nothing was ever swapped).
fn burst(game: &Game) -> Vec<String> {
    let rest = || std::thread::sleep(Duration::from_millis(1));
    let quiet = game.all_events().len();
    for round in 0..60 {
        for up in [false, true] {
            key(game, BURST[round % BURST.len()], up);
            rest();
        }
        if round % 3 == 0 {
            let turn = if round % 2 == 0 { 120 } else { -120 };
            unsafe { mouse_event(MOUSEEVENTF_WHEEL, 0, 0, turn, 0) };
            rest();
        }
    }
    let wanted = burst_events().len();
    wait(3_000, || game.all_events().len() >= quiet + wanted);
    pause(200);
    game.all_events().split_off(quiet)
}

#[test]
#[ignore = "sends keys and moves the mouse"]
fn skill_timer_live_1_real_keys() {
    let mut checks = Checks::begin("技能倒數：真的按鍵、兩個視窗");
    let root = checks.root();
    let small = Game::start_as(&root, "D2R.exe", "small", [0, 0, 1920, 1083], true, -4);
    let large = Game::start_as(&root, "D2R.exe", "large", [-1920, 0, 3840, 2018], true, -4);
    let other = Game::start(&root, "OtherProgram.exe", "other", [100, 700, 300, 200]);
    small.to_front();
    pause(300);
    point_at(free_spot(&small));
    let without_panel = burst(&small);
    let _rig = Rig::new(&root, vec![("A", small.pid()), ("B", large.pid())]);

    small.to_front();
    checks.check("遊戲在前景時顯示", wait(1_500, is_shown));
    point_at(free_spot(&small));
    let quiet = small.all_events().len();
    press(&small, F9);
    press(&small, F10);
    press(&small, F11);
    checks.check("F9 開始倒數", left("A", "f9").is_some());
    checks.check("F10 開始倒數", left("A", "f10").is_some());
    checks.check("只按 F11 不算 Shift+F11", left("A", "shift").is_none());
    {
        let _held = Held::new(&small, &[SHIFT]);
        press(&small, F11);
    }
    checks.check("Shift+F11 開始倒數", left("A", "shift").is_some());
    button(&small, MOUSEEVENTF_MIDDLEDOWN, 0);
    button(&small, MOUSEEVENTF_MIDDLEUP, 0);
    button(&small, MOUSEEVENTF_WHEEL, -120);
    pause(60);
    checks.check("中鍵開始倒數", left("A", "middle").is_some());
    checks.check("滾輪往下不算往上", left("A", "wheel").is_none());
    button(&small, MOUSEEVENTF_WHEEL, 120);
    button(&small, MOUSEEVENTF_XDOWN, 1);
    button(&small, MOUSEEVENTF_XUP, 1);
    pause(60);
    checks.check("滾輪往上開始倒數", left("A", "wheel").is_some());
    checks.check("側鍵開始倒數", left("A", "side").is_some());
    let wanted = [
        "down 78",
        "up 78",
        "down 79",
        "up 79",
        "down 7A",
        "up 7A",
        "down 10",
        "down 7A",
        "up 7A",
        "up 10",
        "middle",
        "wheel",
        "turned -120",
        "wheel",
        "turned 120",
        "side 1",
    ];
    let heard = small.all_events().split_off(quiet);
    checks.check(
        "這些按鍵假遊戲全部照順序收到",
        heard
            .iter()
            // Windows adds the plain version of a side button as well.
            .filter(|event| !event.starts_with("activate"))
            .eq(wanted.iter()),
    );
    capture("skill-timer-1-六個倒數", around(&place()));

    let before = left("A", "f9").unwrap();
    other.to_front();
    checks.check("切到其他程式時隱藏", wait(500, || !is_shown()));
    press(&other, F9);
    small.to_front();
    checks.check("回到遊戲又顯示", wait(500, is_shown));
    checks.check(
        "在其他程式按的 F9 不算，倒數繼續走",
        left("A", "f9").is_some_and(|now| now < before),
    );

    let settled = |game: &Game| {
        game.to_front();
        pause(400);
        place()
    };
    let places = [settled(&small), settled(&large)];
    let mut slowest = 0;
    for _ in 0..4 {
        for (index, game) in [&small, &large].into_iter().enumerate() {
            game.to_front();
            let started = Instant::now();
            let done = wait(1_000, || is_shown() && place() == places[index]);
            slowest = slowest.max(if done {
                started.elapsed().as_millis()
            } else {
                9_999
            });
        }
    }
    checks.check(&format!("換視窗最慢 {slowest} 毫秒跟上"), slowest <= 200);

    checks.check("另一個帳號沒有倒數", left("B", "f9").is_none());
    let first = left("A", "f9").unwrap();
    press(&large, F9);
    checks.check(
        "在大視窗按 F9 只算那個帳號的",
        left("B", "f9").is_some_and(|left| left > 299_000)
            && left("A", "f9").is_some_and(|left| left <= first),
    );
    press(&large, PAGE_DOWN);
    checks.check("PageDown 換了大視窗的配置", profile() == "b");
    press(&large, F9);
    checks.check("新的配置照它自己的技能倒數", left("B", "fade").is_some());
    small.to_front();
    pause(300);
    checks.check(
        "切回來：配置沒變，倒數還在走",
        profile() == "a" && left("A", "f9").is_some_and(|left| left < first && left > 200_000),
    );

    let _ = input_listener::take_held_times();
    let heard = burst(&small);
    for (index, (sent, plain)) in burst_events().iter().zip(&without_panel).enumerate() {
        if sent != plain {
            println!("  沒有面板時第 {index} 個：送出 {sent}，收到 {plain}");
        }
    }
    let changed = (0..heard.len().max(without_panel.len()))
        .find(|index| heard.get(*index) != without_panel.get(*index));
    if let Some(index) = changed {
        let from = index.saturating_sub(3);
        println!(
            "  從第 {index} 個起不同\n  沒有面板 {:?}\n  有面板   {:?}",
            without_panel.iter().skip(from).take(9).collect::<Vec<_>>(),
            heard.iter().skip(from).take(9).collect::<Vec<_>>()
        );
    }
    checks.check(
        &format!(
            "快速連續 {} 個輸入：遊戲收到的次數和順序，和沒有面板時完全一樣",
            heard.len()
        ),
        changed.is_none() && heard.len() == burst_events().len(),
    );
    let mut held = input_listener::take_held_times();
    held.sort();
    let slowest = held.last().copied().unwrap_or(Duration::MAX);
    checks.check(
        &format!(
            "掛鉤處理 {} 次，中位數 {:.1?}，最慢 {slowest:.1?}",
            held.len(),
            held[held.len() / 2]
        ),
        held.len() >= 140 && slowest < Duration::from_millis(1),
    );
    checks.check(
        "全程沒有搶走焦點",
        small.is_front() && small.events("size 1") == 0,
    );
    checks.finish();
}

#[test]
#[ignore = "moves the mouse and switches windows"]
fn skill_timer_live_2_moving_in_the_game() {
    let mut checks = Checks::begin("技能倒數：真的滑鼠穿透、拖動與固定");
    let root = checks.root();
    let game = Game::start_as(&root, "D2R.exe", "main", [0, 0, 1920, 1080], true, -4);
    let rig = Rig::new(&root, vec![("A", game.pid())]);
    game.to_front();
    checks.check("遊戲在前景時顯示", wait(1_500, is_shown));
    press(&game, F9);
    press(&game, F10);
    let quiet = noticed(&game);
    checks.check("平常 50 個點全部打到遊戲", hits(&game) == THROUGH);
    let start = place();
    let spots = [
        middle(),
        (start.left + 6, start.top + 6),
        (start.left + start.width - 6, start.top + start.height - 6),
    ];
    for spot in spots {
        click(spot, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP);
        click(spot, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP);
        click(spot, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP);
    }
    let after = noticed(&game);
    checks.check(
        "3 個位置的左鍵、右鍵、中鍵遊戲都收到",
        [0, 1, 2].map(|kind| after[kind] - quiet[kind]) == [3, 3, 3] && !is_moving(),
    );
    let quiet = after;

    point_at(middle());
    for (keys, name) in [
        (vec![CTRL], "只按 Ctrl"),
        (vec![CTRL, ALT, SHIFT], "Ctrl+Alt+Shift"),
    ] {
        let _held = Held::new(&game, &keys);
        checks.check(&format!("{name}：仍然穿透"), hits(&game) == THROUGH);
    }
    {
        let _held = Held::new(&game, &[CTRL, ALT]);
        checks.check("按住 Ctrl+Alt：整塊都點得到", hits(&game) == SOLID);
        key(&game, CTRL, true);
        pause(120);
        checks.check("只剩 Alt：仍然穿透", hits(&game) == THROUGH);
        key(&game, CTRL, false);
        point_at((start.left, start.top - 200));
        checks.check(
            "Ctrl+Alt 但滑鼠不在面板上：仍然穿透",
            hits(&game) == THROUGH,
        );
    }
    let from = middle();
    {
        point_at(from);
        let _held = Held::new(&game, &[CTRL, ALT]);
        click(from, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP);
    }
    checks.check(
        "Ctrl+Alt 加右鍵進入移動模式，整塊都點得到",
        is_moving() && hits(&game) == SOLID,
    );
    capture("skill-timer-2-移動模式", around(&start));
    mouse(MOUSEEVENTF_LEFTDOWN);
    pause(40);
    for step in 1..=10 {
        let _ = unsafe { SetCursorPos(from.0 - 15 * step, from.1 - 9 * step) };
        pause(15);
    }
    pause(80);
    mouse(MOUSEEVENTF_LEFTUP);
    pause(150);
    let moved = Rect {
        left: start.left - 150,
        top: start.top - 90,
        ..start
    };
    checks.check("拖到哪就在哪", place() == moved);
    press(&game, F11);
    let at = (from.0 - 150, from.1 - 90);
    click(at, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP);
    checks.check(
        "右鍵固定後，50 個點又全部打到遊戲",
        wait(500, || !is_moving()) && hits(&game) == THROUGH,
    );
    checks.check(
        "移動過程遊戲沒有收到點擊，也沒有失去焦點",
        noticed(&game) == quiet && game.is_front(),
    );
    click(at, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP);
    checks.check(
        "固定後點面板，遊戲有收到",
        wait(500, || game.events("left") == quiet[0] + 1),
    );
    checks.check(
        "移動沒有影響倒數",
        ["f9", "f10"].iter().all(|id| left("A", id).is_some()),
    );
    drop(rig);

    let _rig = Rig::new(&root, vec![("A", game.pid())]);
    checks.check(
        "重開後在同一個位置，而且是鎖定的",
        wait(1_500, || is_shown() && place() == moved) && hits(&game) == THROUGH,
    );
    checks.finish();
}

/// No keys, clicks or windows in front: may run at any time.
#[test]
#[ignore = "installs the input hooks for a moment"]
fn skill_timer_live_3_switching_off_leaves_nothing() {
    let root = std::env::temp_dir().join(format!(
        "d2rhub-skill-timer-switch-{}",
        uuid::Uuid::new_v4().simple()
    ));
    let rig = Rig::new(&root, Vec::new());
    for _ in 0..3 {
        rig.change(json!({"enabled": false}));
        assert!(panel().is_none());
        assert!(!rig.timer.is_running());
        assert!(wait(3_000, || !input_listener::is_listening()));
        rig.change(json!({"enabled": true}));
        assert!(rig.timer.is_running());
        assert!(wait(3_000, || {
            panel().is_some() && input_listener::is_listening()
        }));
    }
    rig.timer.shut_down();
    assert!(panel().is_none() && wait(3_000, || !input_listener::is_listening()));
    drop(rig);
    let _ = std::fs::remove_dir_all(root);
}

/// Only a release build says something about the processor time.
#[test]
#[ignore = "sends keys and needs the foreground for half a minute"]
fn skill_timer_live_4_processor_time() {
    let mut checks = Checks::begin("技能倒數：處理器用量");
    let root = checks.root();
    let game = Game::start_as(&root, "D2R.exe", "main", [0, 0, 1920, 1080], true, -4);
    let _rig = Rig::new(&root, vec![("A", game.pid())]);
    game.to_front();
    checks.check("遊戲在前景時顯示", wait(1_500, is_shown));
    let idle = processor_share();
    checks.check(
        &format!("沒有倒數：單一核心的 {idle:.2}%"),
        idle < 1.0 && game.is_front(),
    );
    let _held = Held::new(&game, &[SHIFT]);
    press(&game, F11);
    drop(_held);
    point_at(free_spot(&game));
    for code in [F9, F10, 0x77] {
        press(&game, code);
    }
    button(&game, MOUSEEVENTF_MIDDLEDOWN, 0);
    button(&game, MOUSEEVENTF_MIDDLEUP, 0);
    button(&game, MOUSEEVENTF_WHEEL, 120);
    let running = ["f9", "f10", "shift", "middle", "wheel", "side"]
        .iter()
        .filter(|id| left("A", id).is_some())
        .count();
    let busy = processor_share();
    checks.check(
        &format!("{running} 個同時倒數：單一核心的 {busy:.2}%"),
        running == 6 && busy <= 3.0 && game.is_front(),
    );
    checks.finish();
}

/// The pixels of the screen, as people see them.
struct Screen {
    dc: HDC,
    bitmap: HBITMAP,
    place: Rect,
}

impl Screen {
    fn new(place: Rect) -> Self {
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(screen);
            let bitmap = CreateCompatibleBitmap(screen, place.width, place.height);
            SelectObject(dc, bitmap);
            ReleaseDC(None, screen);
            Self { dc, bitmap, place }
        }
    }

    fn grab(&self) -> Vec<u32> {
        let Rect {
            left,
            top,
            width,
            height,
        } = self.place;
        let mut pixels = vec![0u32; (width * height) as usize];
        unsafe {
            let screen = GetDC(None);
            let how = SRCCOPY | CAPTUREBLT;
            BitBlt(self.dc, 0, 0, width, height, screen, left, top, how).unwrap();
            ReleaseDC(None, screen);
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
            let into = Some(pixels.as_mut_ptr().cast());
            let rows = GetDIBits(
                self.dc,
                self.bitmap,
                0,
                height as u32,
                into,
                &mut info,
                DIB_RGB_COLORS,
            );
            assert_eq!(rows, height, "the screen could not be read");
        }
        pixels
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bitmap);
        }
    }
}

/// Watches the panel on the largest window the user plays in, placed so that
/// the whole panel is on this screen.
#[test]
#[ignore = "switches windows and sends keys"]
fn skill_timer_live_5_smooth_on_the_screen() {
    let mut checks = Checks::begin("技能倒數：畫面更新");
    let root = checks.root();
    let game = Game::start_as(&root, "D2R.exe", "main", [-960, -940, 3840, 2018], true, -4);
    let rig = Rig::new(&root, vec![("A", game.pid())]);
    let skills: Vec<Value> = [155, 149, 58, 57, 50, 40]
        .iter()
        .map(|skill| json!({"id": skill.to_string(), "skill": skill, "key": "F9", "seconds": 15, "warn": 5}))
        .collect();
    rig.change(json!({"profiles": [{"id": "a", "name": "A", "class": "sor", "skills": skills}]}));
    game.to_front();
    checks.check("遊戲在前景時顯示", wait(1_500, is_shown));
    pause(500);
    let screen = Screen::new(place());
    let ground = Screen::new(Rect {
        left: place().left - 8,
        width: 1,
        height: 1,
        ..place()
    })
    .grab()[0];
    let covered = |pixels: &[u32]| pixels.iter().filter(|pixel| **pixel != ground).count();
    let full = covered(&screen.grab());
    let whole = (place().width * place().height) as usize;
    checks.check(
        &format!("擷取得到面板：{full}／{whole} 個點"),
        full * 2 > whole,
    );
    press(&game, F9);
    let started = Instant::now();
    let (mut seen, mut gone, mut back) = (0, 0, 0);
    let mut changes = Vec::new();
    let mut frames: [Vec<u32>; 2] = [screen.grab(), Vec::new()];
    while started.elapsed() < Duration::from_millis(14_500) {
        let pixels = screen.grab();
        seen += 1;
        gone += usize::from(covered(&pixels) * 10 < full * 9);
        if pixels != frames[0] {
            let now = started.elapsed();
            // Until the red phase nothing changes and at once changes back.
            let quick = changes
                .last()
                .is_some_and(|before| now - *before < Duration::from_millis(200));
            if quick && now < Duration::from_millis(9_500) {
                let [middle, first] = &frames;
                back += (0..first.len())
                    .filter(|at| pixels[*at] == first[*at] && pixels[*at] != middle[*at])
                    .count();
            }
            changes.push(now);
            frames.swap(0, 1);
            frames[0] = pixels;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let mut between: Vec<f64> = changes
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).as_secs_f64() * 1000.0)
        .collect();
    between.sort_by(f64::total_cmp);
    let at = |share: f64| {
        let last = between.len().saturating_sub(1) as f64;
        between
            .get((last * share) as usize)
            .copied()
            .unwrap_or(f64::MAX)
    };
    checks.check("畫面有在更新", between.len() > 100);
    checks.check(
        &format!("看了 {seen} 次，面板都在（不見 {gone} 次）"),
        seen > 500 && gone == 0,
    );
    checks.check(&format!("變了又馬上變回去的點：{back} 個"), back == 0);
    checks.check(
        &format!(
            "每次更新間隔：中位數 {:.0}、95% 在 {:.0} 以內、最長 {:.0} 毫秒，共 {} 次",
            at(0.5),
            at(0.95),
            at(1.0),
            changes.len()
        ),
        // The screen itself changes every 17 ms: at most one of them late.
        at(0.5) <= 36.0 && at(0.95) <= 55.0,
    );
    checks.finish();
}

//! The bar on stand-in game windows far outside the screen. Foreground, keys,
//! cursor and time are made up; whether a click passes through is asked from
//! Windows itself. The real mouse is never touched.

use super::settings::{Position, UNITS_PER_HEIGHT};
use super::settings_tests::{changes, TestDirectory};
use super::sound::{Playing, Speech};
use super::source::{Feed, Origin};
use super::window::{self, with_bar, Probe};
use super::zones::{Zone, ZoneNames};
use super::{Shared, TzBarHost};
use crate::capabilities::game_overlay::finder::Desktop;
use crate::capabilities::game_overlay::geometry::Rect;
use crate::capabilities::game_overlay::mover::Keys;
use crate::capabilities::game_overlay::window::{client_rect, window_rect};
use parking_lot::{Mutex, MutexGuard};
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetForegroundWindow, GetWindowLongPtrW,
    IsWindowVisible, RegisterClassW, SendMessageW, SetWindowPos, WindowFromPoint, GWL_EXSTYLE,
    MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    WS_VISIBLE,
};

/// The interface language is one for the whole program.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const CTRL_ALT: Keys = Keys {
    ctrl: true,
    alt: true,
    shift: false,
};

thread_local! {
    static WALL: Cell<i64> = const { Cell::new(0) };
}

fn wall_clock() -> i64 {
    WALL.get()
}

struct World {
    clock: Cell<u64>,
    front: Cell<HWND>,
    hub: HWND,
    games: RefCell<Vec<HWND>>,
    keys: Cell<Keys>,
    cursor: Cell<(i32, i32)>,
}

struct FakeDesktop(Rc<World>);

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

#[derive(Clone, Default)]
struct Host {
    changed: Arc<AtomicUsize>,
    /// What was said, or `None` for the chime alone.
    played: Arc<Mutex<Vec<Option<String>>>>,
}

impl TzBarHost for Host {
    fn changed(&self) {
        self.changed.fetch_add(1, Ordering::Relaxed);
    }
    fn play(&self, speech: Option<Speech>) -> Option<Playing> {
        self.played.lock().push(speech.map(|speech| speech.text));
        None
    }
}

unsafe extern "system" fn plain(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, message, w, l)
}

fn create_window(title: &str, left: i32, top: i32, width: i32, height: i32) -> HWND {
    let class = w!("D2RHubTzBarTestGame");
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(plain),
            lpszClassName: class,
            ..Default::default()
        });
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class,
            &HSTRING::from(title),
            WS_POPUP | WS_VISIBLE,
            left,
            top,
            width,
            height,
            None,
            None,
            None,
            None,
        )
        .unwrap()
    }
}

struct Stage {
    world: Rc<World>,
    shared: Arc<Shared>,
    host: Host,
    stop: Arc<AtomicBool>,
    main: HWND,
    small: HWND,
    root: TestDirectory,
    foreground: HWND,
    _alone: MutexGuard<'static, ()>,
}

fn event() -> Feed {
    let zone = |codes: &[&str], start: i64, end: i64| Zone {
        names: ZoneNames::Codes(codes.iter().map(|code| code.to_string()).collect()),
        start,
        end,
    };
    Feed {
        zones: vec![
            zone(&["Tristram", "Catacombs"], 0, 1799),
            zone(&["Blood_Moor", "Den_of_Evil"], 1800, 3599),
        ],
        origin: Some(Origin::Public),
        updated_at: Some(0),
        ..Feed::default()
    }
}

impl Stage {
    fn new() -> Self {
        let alone = ONE_AT_A_TIME.lock();
        crate::capabilities::game_overlay::project_language("zh-TW");
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        WALL.set(100);
        let root = TestDirectory::new();
        let main = create_window("Main", -9000, -9000, 3840, 2018);
        let small = create_window("Small", -5000, -9000, 1920, 1083);
        let world = Rc::new(World {
            clock: Cell::new(1_000_000),
            front: Cell::new(main),
            hub: HWND(0x7777 as *mut _),
            games: RefCell::new(vec![main, small]),
            keys: Cell::default(),
            cursor: Cell::default(),
        });
        let host = Host::default();
        let shared = Arc::new(Shared {
            store: root.open(),
            feed: Mutex::new((event(), 1)),
            unlocked: AtomicBool::new(false),
            preview: AtomicBool::new(false),
            host: Box::new(host.clone()),
        });
        let stop = Arc::new(AtomicBool::new(false));
        window::open(
            shared.clone(),
            Box::new(FakeDesktop(world.clone())),
            wall_clock,
            stop.clone(),
        )
        .unwrap();
        Self {
            world,
            shared,
            host,
            stop,
            main,
            small,
            root,
            foreground: unsafe { GetForegroundWindow() },
            _alone: alone,
        }
    }

    fn probe(&self) -> Probe {
        with_bar(|bar| bar.probe())
    }

    fn send(&self, message: u32) -> isize {
        unsafe { SendMessageW(self.probe().bar, message, None, None).0 }
    }

    fn step(&self) -> Probe {
        self.send(WM_TIMER);
        self.probe()
    }

    fn after(&self, milliseconds: u64) -> Probe {
        self.world.clock.set(self.world.clock.get() + milliseconds);
        self.step()
    }

    fn place(&self) -> Rect {
        self.probe().shown.expect("the bar is shown")
    }

    fn point(&self, left: i32, top: i32) {
        self.world.cursor.set((left, top));
    }

    fn point_at_bar(&self) {
        let place = self.place();
        self.point(place.left + 20, place.top + 20);
    }

    /// Which of 60 points over the whole bar belong to the bar, and to a game.
    fn hits(&self, game: HWND) -> (usize, usize) {
        let probe = self.probe();
        let place = probe.shown.expect("the bar is shown");
        let (mut bar, mut below) = (0, 0);
        for row in 0..5 {
            for column in 0..12 {
                let point = POINT {
                    x: place.left + 7 + column * (place.width - 15) / 11,
                    y: place.top + 7 + row * (place.height - 15) / 4,
                };
                let hit = unsafe { WindowFromPoint(point) };
                bar += usize::from(hit == probe.bar);
                below += usize::from(hit == game);
            }
        }
        (bar, below)
    }

    /// Ctrl+Alt and a right click on the bar.
    fn enter(&self) {
        self.point_at_bar();
        self.world.keys.set(CTRL_ALT);
        self.step();
        self.send(WM_RBUTTONDOWN);
        self.send(WM_RBUTTONUP);
        self.world.keys.set(Keys::default());
        assert!(self.step().moving);
    }

    fn drag(&self, right: i32, down: i32) {
        self.send(WM_LBUTTONDOWN);
        let (left, top) = self.world.cursor.get();
        self.point(left + right, top + down);
        self.send(WM_MOUSEMOVE);
        self.send(WM_LBUTTONUP);
    }

    fn right_click(&self) {
        self.send(WM_RBUTTONDOWN);
        self.send(WM_RBUTTONUP);
    }

    fn change(&self, value: serde_json::Value) -> Probe {
        self.shared.store.change(changes(value)).unwrap();
        self.step()
    }

    fn expected(&self, game: HWND, scale: f64) -> Rect {
        let place = self.place();
        let position = self.shared.store.settings().position;
        position.place(
            &client_rect(game).unwrap(),
            place.width,
            place.height,
            scale,
        )
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        window::close();
        for game in [self.main, self.small] {
            let _ = unsafe { DestroyWindow(game) };
        }
        crate::capabilities::game_overlay::project_language("zh-CN");
    }
}

const THROUGH: (usize, usize) = (0, 60);
const SOLID: (usize, usize) = (60, 0);

fn natural(height: i32) -> f64 {
    f64::from(height) / UNITS_PER_HEIGHT
}

#[test]
fn every_click_passes_through_and_the_control_group_is_stopped() {
    let stage = Stage::new();
    stage.step();
    assert_eq!(stage.hits(stage.main), THROUGH);
    let bar = stage.probe().bar;
    let style = unsafe { GetWindowLongPtrW(bar, GWL_EXSTYLE) } as u32;
    for flag in [
        WS_EX_LAYERED,
        WS_EX_TRANSPARENT,
        WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST,
    ] {
        assert_ne!(style & flag.0, 0);
    }
    assert_eq!(stage.send(WM_MOUSEACTIVATE), MA_NOACTIVATE as isize);

    // Only while it can be moved does the bar stop the mouse, gaps included.
    stage.shared.unlocked.store(true, Ordering::Release);
    stage.step();
    assert_eq!(stage.hits(stage.main), SOLID);
    stage.shared.unlocked.store(false, Ordering::Release);
    stage.step();
    assert_eq!(stage.hits(stage.main), THROUGH);
    assert_eq!(unsafe { GetForegroundWindow() }, stage.foreground);
}

#[test]
fn only_ctrl_alt_over_the_bar_makes_it_clickable() {
    let stage = Stage::new();
    stage.step();
    stage.point_at_bar();
    let keys = |ctrl, alt, shift| Keys { ctrl, alt, shift };
    for held in [
        keys(true, false, false),
        keys(false, true, false),
        keys(true, true, true),
    ] {
        stage.world.keys.set(held);
        assert!(!stage.step().tip_shown);
        assert_eq!(stage.hits(stage.main), THROUGH);
    }
    let place = stage.place();
    stage.world.keys.set(CTRL_ALT);
    stage.point(place.left - 50, place.top);
    stage.step();
    assert_eq!(stage.hits(stage.main), THROUGH);

    stage.point_at_bar();
    let probe = stage.step();
    assert!(probe.tip_shown);
    // The explanation itself never stops the mouse.
    let style = unsafe { GetWindowLongPtrW(probe.tip, GWL_EXSTYLE) } as u32;
    assert_ne!(style & WS_EX_TRANSPARENT.0, 0);
    assert_eq!(stage.hits(stage.main), SOLID);
    stage.world.keys.set(Keys::default());
    assert!(!stage.step().tip_shown);
    assert_eq!(stage.hits(stage.main), THROUGH);
    stage.right_click();
    assert!(!stage.probe().moving);
}

#[test]
fn it_is_dragged_and_pinned_in_the_game() {
    let stage = Stage::new();
    stage.step();
    stage.enter();
    assert_eq!(stage.hits(stage.main), SOLID);
    let before = stage.place();
    stage.drag(-300, 120);
    let moved = stage.place();
    assert_eq!(
        (moved.left, moved.top),
        (before.left - 300, before.top + 120)
    );
    // Released, therefore saved.
    assert_ne!(stage.shared.store.settings().position, Position::default());

    let client = client_rect(stage.main).unwrap();
    stage.drag(-9000, -9000);
    let place = stage.place();
    assert_eq!((place.left, place.top), (client.left, client.top));
    stage.drag(20_000, 20_000);
    let place = stage.place();
    assert_eq!(
        (place.right(), place.bottom()),
        (client.right(), client.bottom())
    );
    stage.drag(-1500, -900);
    stage.right_click();
    let probe = stage.probe();
    assert!(!probe.moving && probe.click_through);
    assert_eq!(stage.hits(stage.main), THROUGH);
    assert_eq!(stage.place(), stage.expected(stage.main, natural(2018)));
    let reopened = stage.root.open();
    assert_eq!(
        reopened.settings().position,
        stage.shared.store.settings().position
    );
    assert_eq!(unsafe { GetForegroundWindow() }, stage.foreground);
}

#[test]
fn moving_in_the_game_ends_by_itself() {
    let stage = Stage::new();
    stage.step();
    stage.enter();
    assert!(stage.after(14_900).moving);
    assert!(!stage.after(200).moving);
    assert_eq!(stage.hits(stage.main), THROUGH);

    stage.enter();
    stage.world.front.set(HWND(1 as *mut _));
    let probe = stage.step();
    assert!(probe.shown.is_none() && !probe.moving);
    assert!(!unsafe { IsWindowVisible(probe.bar) }.as_bool());
    stage.world.front.set(stage.main);
    stage.step();
    assert_eq!(stage.hits(stage.main), THROUGH);
}

#[test]
fn unlocking_in_the_settings_lasts_until_it_is_locked() {
    let stage = Stage::new();
    stage.step();
    stage.shared.unlocked.store(true, Ordering::Release);
    assert!(stage.step().tip_shown);
    assert!(stage.after(600_000).unlocked);
    // D2RHub itself may be in front; another program hides the bar.
    stage.world.front.set(stage.world.hub);
    assert!(stage.step().shown.is_some());
    stage.world.front.set(HWND(1 as *mut _));
    assert!(stage.step().shown.is_none());
    stage.world.front.set(stage.main);
    assert!(stage.step().unlocked);
    assert_eq!(stage.hits(stage.main), SOLID);

    stage.point_at_bar();
    let before = stage.place();
    stage.drag(-200, 40);
    assert_eq!(stage.place().left, before.left - 200);
    assert!(stage.probe().unlocked);

    // A right click on the bar also ticks the box in the settings.
    let told = stage.host.changed.load(Ordering::Relaxed);
    stage.right_click();
    assert!(!stage.shared.unlocked.load(Ordering::Acquire));
    assert_eq!(stage.host.changed.load(Ordering::Relaxed), told + 1);
    assert_eq!(stage.hits(stage.main), THROUGH);
    let stored = serde_json::to_string(&*stage.root.open().settings()).unwrap();
    assert!(!stored.contains("unlocked"));
}

#[test]
fn it_moves_to_the_window_in_front_and_adapts_to_it() {
    let stage = Stage::new();
    for _ in 0..3 {
        for (game, height, setting_width, right, top) in [
            (stage.main, 2018, 0, 291, 6),
            (stage.small, 1083, 1, 156, 3),
        ] {
            stage.world.front.set(game);
            stage.step();
            let (place, client) = (stage.place(), client_rect(game).unwrap());
            assert_eq!(client.right() - place.right(), right);
            assert_eq!(place.top - client.top, top);
            assert_eq!(place.height, [76, 67][setting_width]);
            assert_eq!(place, stage.expected(game, natural(height)));
            assert_eq!(stage.hits(game), THROUGH);
        }
    }
    stage.change(json!({ "follow_window_size": false }));
    let small = stage.place();
    stage.world.front.set(stage.main);
    stage.step();
    let main = stage.place();
    assert_eq!((main.width, main.height), (small.width, small.height));
}

#[test]
fn it_follows_a_moved_window_and_comes_back_when_pushed_away() {
    let stage = Stage::new();
    stage.step();
    let before = stage.place();
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    unsafe { SetWindowPos(stage.main, None, -8900, -8950, 0, 0, flags) }.unwrap();
    stage.step();
    let place = stage.place();
    assert_eq!(
        (place.left, place.top),
        (before.left + 100, before.top + 50)
    );
    let bar = stage.probe().bar;
    unsafe { SetWindowPos(bar, None, place.left + 77, place.top + 33, 0, 0, flags) }.unwrap();
    stage.step();
    assert_eq!(window_rect(bar), Some(place));
}

#[test]
fn a_chosen_window_keeps_the_bar_unless_it_is_covered() {
    let stage = Stage::new();
    stage.world.front.set(stage.small);
    stage.change(json!({ "target_window": "Main" }));
    assert_eq!(stage.place(), stage.expected(stage.main, natural(2018)));

    let place = stage.place();
    let flags = SWP_NOSIZE | SWP_NOACTIVATE;
    let cover = |left, top| {
        unsafe { SetWindowPos(stage.small, HWND::default(), left, top, 0, 0, flags) }.unwrap()
    };
    cover(place.left - 100, place.top - 100);
    assert!(stage.after(300).shown.is_none());
    cover(-5000, -9000);
    assert!(stage.after(300).shown.is_some());

    stage.change(json!({ "target_window": "Nobody" }));
    assert!(stage.after(300).shown.is_none());
}

#[test]
fn it_shows_behind_the_hub_only_while_its_settings_are_open() {
    let stage = Stage::new();
    stage.step();
    stage.world.front.set(stage.world.hub);
    assert!(stage.step().shown.is_none());
    stage.shared.preview.store(true, Ordering::Release);
    assert!(stage.step().shown.is_some());
    stage.shared.preview.store(false, Ordering::Release);
    assert!(stage.step().shown.is_none());
}

#[test]
fn a_longer_text_grows_away_from_the_pinned_edge() {
    let stage = Stage::new();
    stage.step();
    let before = stage.place();
    WALL.set(1800);
    stage.step();
    let after = stage.place();
    assert_ne!(after.width, before.width);
    assert_eq!(after.right(), before.right());
}

#[test]
fn every_choice_changes_the_bar_at_once() {
    let stage = Stage::new();
    stage.step();
    let picture = |probe: &Probe| probe.bitmap.as_ref().unwrap().pixels.clone();
    let mut last = picture(&stage.probe());
    for change in [
        json!({ "show_current": false }),
        json!({ "show_current": true }),
        json!({ "layout": "vertical" }),
        json!({ "order": "ncr" }),
        json!({ "font_size": 24 }),
        json!({ "bold": false }),
        json!({ "current_color": "#112233" }),
        json!({ "next_color": "#445566" }),
        json!({ "time_color": "#778899" }),
        json!({ "progress_place": "top" }),
        json!({ "show_progress": false }),
        json!({ "background_opacity": 60 }),
        json!({ "font_family": "Segoe UI" }),
        json!({ "favorites": ["blood_moor"] }),
        json!({ "follow_window_size": false }),
    ] {
        let now = picture(&stage.change(change.clone()));
        assert!(now != last, "{change}");
        last = now;
    }
}

#[test]
fn another_language_is_used_from_the_next_moment_on() {
    let stage = Stage::new();
    let label = |probe: Probe| probe.texts.unwrap()[0].0.clone();
    assert_eq!(label(stage.step()), "剩餘時間");
    crate::capabilities::game_overlay::project_language("en-US");
    let probe = stage.step();
    assert_eq!(probe.texts.as_ref().unwrap()[1].1, "★ Tristram, Catacombs");
    assert_eq!(label(probe), "Time Left");
    crate::capabilities::game_overlay::project_language("zh-CN");
    assert_eq!(label(stage.step()), "剩余时间");
}

#[test]
fn a_reminder_blinks_for_ten_seconds_and_speaks_only_when_asked_to() {
    let stage = Stage::new();
    // Starting up with a favourite: reminded once, by the chime alone.
    let probe = stage.step();
    assert!(probe.blinking && !probe.blank);
    assert_eq!(*stage.host.played.lock(), [None]);
    assert!(stage.after(600).blank);
    assert!(!stage.after(500).blank);
    WALL.set(110);
    assert!(!stage.after(9_000).blinking);
    assert_eq!(stage.host.played.lock().len(), 1);

    // The next favourite is queued while another program is in front.
    stage.change(json!({ "speak_favorites": true, "favorites": ["blood_moor"] }));
    stage.world.front.set(HWND(1 as *mut _));
    WALL.set(1500);
    stage.step();
    assert_eq!(
        stage.host.played.lock().last().unwrap().as_deref(),
        Some("最愛場景鮮血荒地，五分鐘後開始")
    );
    WALL.set(1800);
    stage.step();
    stage.step();
    let played = stage.host.played.lock().clone();
    assert_eq!(played.len(), 3);
    assert_eq!(played[2].as_deref(), Some("最愛場景鮮血荒地，已經開始"));
}

#[test]
fn reminders_can_be_switched_off() {
    let stage = Stage::new();
    stage.change(json!({ "remind_favorites": false }));
    assert!(!stage.probe().blinking);
    assert_eq!(stage.host.played.lock().len(), 0);
    // Switching them on does not bring up what has already begun.
    WALL.set(101);
    stage.change(json!({ "remind_favorites": true }));
    assert!(!stage.probe().blinking);
}

#[test]
fn stopping_hides_the_bar_at_once() {
    let stage = Stage::new();
    assert!(stage.step().shown.is_some());
    stage.stop.store(true, Ordering::Release);
    let probe = stage.step();
    assert!(probe.shown.is_none());
    assert!(!unsafe { IsWindowVisible(probe.bar) }.as_bool());
}

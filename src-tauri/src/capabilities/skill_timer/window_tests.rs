//! The panel on stand-in game windows far outside the screen. Foreground,
//! keys, cursor and time are made up; whether a click passes through is asked
//! from Windows itself. The real mouse and keyboard are never touched.

use super::catalog;
use super::keys::WHEEL_UP;
use super::leave::{Address, Connection};
use super::look;
use super::settings::Store;
use super::sound::{Player, Reminder};
use super::window::{self, with_panel, Network, Probe};
use super::{Shared, SkillTimerHost};
use crate::capabilities::game_overlay::fake_desktop::{
    assert_focus_is_elsewhere, create_window, create_window_on_top, FakeDesktop, World, CTRL_ALT,
    ONE_AT_A_TIME,
};
use crate::capabilities::game_overlay::geometry::Rect;
use crate::capabilities::game_overlay::mover::Keys;
use crate::capabilities::game_overlay::window::{
    client_rect, window_rect, windows_above, MovablePanel,
};
use crate::capabilities::game_overlay::{project_language, Language};
use crate::input_listener::{KeyMessage, KEY_MESSAGE};
use parking_lot::{Mutex, MutexGuard};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, GetWindowLongPtrW, SendMessageW, SetWindowPos, WindowFromPoint, GWL_EXSTYLE,
    HWND_BOTTOM, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_TIMER, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

const F1: u16 = 0x70;
const F2: u16 = 0x71;
const F3: u16 = 0x72;
const F9: u16 = 0x78;
const F10: u16 = 0x79;
const F11: u16 = 0x7A;
const PAGE_DOWN: u16 = 0x22;
const MIDDLE: u16 = 0x04;

const MAIN_GAME: u32 = 11;
const SMALL_GAME: u32 = 22;

#[derive(Clone, Default)]
struct Host {
    changed: Arc<AtomicUsize>,
    played: Arc<Mutex<Vec<String>>>,
    /// Account and process of the games D2RHub started.
    started: Arc<Mutex<Vec<(&'static str, u32)>>>,
}

impl SkillTimerHost for Host {
    fn changed(&self) {
        self.changed.fetch_add(1, Ordering::Relaxed);
    }
    fn account_of(&self, pid: u32) -> Option<String> {
        let started = self.started.lock();
        let found = started.iter().find(|(_, known)| *known == pid);
        found.map(|(account, _)| account.to_string())
    }
    fn process_of(&self, account: &str) -> Option<u32> {
        let started = self.started.lock();
        let found = started.iter().find(|(known, _)| *known == account);
        found.map(|(_, pid)| *pid)
    }
    fn title_of(&self, account: &str) -> Option<String> {
        ["Main", "Small"]
            .into_iter()
            .find(|title| title.starts_with(if account == "A" { 'M' } else { 'S' }))
            .map(str::to_string)
    }
    fn main_account(&self) -> Option<String> {
        Some("A".to_string())
    }
    fn play(&self, _: &mut Player, skill: &str, _: Reminder) {
        self.played.lock().push(skill.to_string());
    }
}

#[derive(Clone, Default)]
struct FakeNetwork(
    Rc<RefCell<HashMap<u32, Option<Vec<Connection>>>>>,
    /// Whether Windows does not answer.
    Rc<Cell<bool>>,
);

impl Network for FakeNetwork {
    fn connections(&mut self, pids: &[u32]) -> Option<Vec<(u32, Connection)>> {
        if self.1.get() {
            return None;
        }
        let known = self.0.borrow();
        let of = |pid: &u32| Some((*pid, known.get(pid)?.clone()?));
        let open = pids.iter().filter_map(of);
        let open = open.flat_map(|(pid, open)| open.into_iter().map(move |it| (pid, it)));
        Some(open.collect())
    }
    fn is_running(&mut self, pid: u32) -> bool {
        !matches!(self.0.borrow().get(&pid), Some(None))
    }
    fn time(&self) -> i64 {
        1_000_000
    }
}

struct Stage {
    world: Rc<World>,
    shared: Arc<Shared>,
    host: Host,
    network: FakeNetwork,
    stop: Arc<AtomicBool>,
    main: HWND,
    small: HWND,
    app_data: PathBuf,
    _alone: MutexGuard<'static, ()>,
}

fn profiles() -> Value {
    json!([
        {"id": "a", "name": "A", "class": "sor", "skills": [
            {"id": "command", "skill": 155, "key": "F9", "seconds": 100, "warn": 10,
             "center": true, "sound": 3},
            {"id": "orders", "skill": 149, "key": "F10", "seconds": 100, "warn": 30,
             "center": true},
            {"id": "frozen", "skill": 50, "key": "F11", "seconds": 300, "group": 1},
            {"id": "shiver", "skill": 40, "key": "F12", "seconds": 300, "group": 1},
            {"id": "tail", "skill": 270, "key": "Middle", "key2": "WheelUp"},
        ]},
        {"id": "b", "name": "B", "class": "ass", "skills": [
            {"id": "fade", "skill": 258, "key": "F9", "seconds": 60},
        ]},
        {"id": "c", "name": "C", "class": "bar", "skills": []},
    ])
}

impl Stage {
    fn new() -> Self {
        let stage = Self::starting_with(None);
        stage.change(json!({"profiles": profiles()}));
        stage
    }

    fn starting_with(file: Option<&str>) -> Self {
        let alone = ONE_AT_A_TIME.lock();
        project_language("zh-TW");
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let app_data = std::env::temp_dir().join(format!(
            "d2rhub-skill-timer-window-{}",
            uuid::Uuid::new_v4().simple()
        ));
        if let Some(text) = file {
            let folder = app_data.join("modules").join("skill-timer");
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("config.json"), text).unwrap();
        }
        let main = create_window("Main", -9_000, -9_000, 3_840, 2_018);
        let small = create_window("Small", -5_000, -9_000, 1_920, 1_083);
        let world = Rc::new(World {
            clock: Cell::new(1_000_000),
            front: Cell::new(main),
            hub: HWND(0x7777 as *mut _),
            games: RefCell::new(vec![main, small]),
            processes: RefCell::new(HashMap::from([
                (main.0 as isize, MAIN_GAME),
                (small.0 as isize, SMALL_GAME),
            ])),
            keys: Cell::default(),
            cursor: Cell::default(),
        });
        let host = Host::default();
        *host.started.lock() = vec![("A", MAIN_GAME), ("B", SMALL_GAME)];
        let shared = Arc::new(Shared {
            store: Store::open(&app_data),
            unlocked: AtomicBool::new(false),
            preview: Mutex::new(None),
            shown_for: Mutex::new(None),
            host: Box::new(host.clone()),
        });
        let network = FakeNetwork::default();
        let stop = Arc::new(AtomicBool::new(false));
        window::open(
            shared.clone(),
            Box::new(FakeDesktop(world.clone())),
            Box::new(network.clone()),
            stop.clone(),
        )
        .unwrap();
        Self {
            world,
            shared,
            host,
            network,
            stop,
            main,
            small,
            app_data,
            _alone: alone,
        }
    }

    fn probe(&self) -> Probe {
        with_panel(|panel| panel.probe())
    }

    fn send(&self, message: u32) -> isize {
        let answer = unsafe { SendMessageW(self.probe().panel, message, None, None).0 };
        assert_focus_is_elsewhere();
        answer
    }

    fn step(&self) -> Probe {
        self.send(WM_TIMER);
        self.probe()
    }

    fn after(&self, milliseconds: u64) -> Probe {
        self.world.clock.set(self.world.clock.get() + milliseconds);
        self.step()
    }

    fn change(&self, value: Value) -> Probe {
        self.shared
            .store
            .change(value.as_object().unwrap())
            .unwrap();
        self.step()
    }

    fn in_front(&self, hwnd: HWND) -> Probe {
        self.world.front.set(hwnd);
        self.step()
    }

    /// As the input hook would report it.
    fn key(&self, code: u16) {
        for down in [true, false] {
            let message = KeyMessage {
                code,
                modifiers: 0,
                down,
                foreground: self.world.front.get(),
            };
            let (wparam, lparam) = message.pack();
            unsafe { SendMessageW(self.probe().panel, KEY_MESSAGE, wparam, lparam) };
        }
    }

    fn left(&self, account: &str, skill: &str) -> Option<i64> {
        with_panel(|panel| panel.left(account, skill))
    }

    fn place(&self) -> Rect {
        self.probe().shown.expect("the panel is shown")
    }

    fn point(&self, left: i32, top: i32) {
        self.world.cursor.set((left, top));
    }

    fn point_at_panel(&self) {
        let place = self.place();
        self.point(place.left + 20, place.top + 20);
    }

    /// Which of 50 points over the whole panel belong to it, and to a game.
    fn hits(&self, game: HWND) -> (usize, usize) {
        let probe = self.probe();
        let place = probe.shown.expect("the panel is shown");
        let (mut panel, mut below) = (0, 0);
        for row in 0..5 {
            for column in 0..10 {
                let point = POINT {
                    x: place.left + 3 + column * (place.width - 6) / 9,
                    y: place.top + 3 + row * (place.height - 6) / 4,
                };
                let hit = unsafe { WindowFromPoint(point) };
                panel += usize::from(hit == probe.panel);
                below += usize::from(hit == game);
            }
        }
        (panel, below)
    }

    /// Ctrl+Alt and a right click on the panel.
    fn enter(&self) {
        self.point_at_panel();
        self.world.keys.set(CTRL_ALT);
        self.step();
        self.right_click();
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

    /// Where the panel belongs on a window by the stored position.
    fn expected(&self, game: HWND, account: &str) -> Rect {
        let (shown, probe) = (self.place(), self.probe());
        let client = client_rect(game).unwrap();
        let settings = self.shared.store.settings();
        let profile = probe.shown_for.unwrap().profile;
        settings.place(account, &profile).on(
            &client,
            shown.width,
            shown.height,
            look::scale(client.height, true, 96),
        )
    }

    fn move_window(&self, hwnd: HWND, left: i32, top: i32) {
        let flags = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER;
        unsafe { SetWindowPos(hwnd, None, left, top, 0, 0, flags) }.unwrap();
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        window::close();
        for game in [self.main, self.small] {
            let _ = unsafe { DestroyWindow(game) };
        }
        let _ = std::fs::remove_dir_all(&self.app_data);
        project_language("zh-CN");
        if !std::thread::panicking() {
            assert_focus_is_elsewhere();
        }
    }
}

const THROUGH: (usize, usize) = (0, 50);
const SOLID: (usize, usize) = (50, 0);

#[test]
fn every_click_passes_through_and_the_control_group_is_stopped() {
    let stage = Stage::new();
    stage.key(F9);
    stage.after(75_000);
    let probe = stage.after(20_000);
    assert_eq!(stage.hits(stage.main), THROUGH);
    assert!(probe.center_shown.is_some());
    let wanted = [
        WS_EX_LAYERED,
        WS_EX_TRANSPARENT,
        WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST,
    ];
    let through = |hwnd: HWND| {
        let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
        wanted.iter().all(|flag| style & flag.0 != 0)
    };
    for window in [probe.panel, probe.center, probe.tip] {
        assert!(through(window));
        let answer = unsafe { SendMessageW(window, WM_MOUSEACTIVATE, None, None) };
        assert_eq!(answer.0, MA_NOACTIVATE as isize);
    }
    stage.enter();
    assert_eq!(stage.hits(stage.main), SOLID);
    let probe = stage.probe();
    assert!(!through(probe.panel) && through(probe.center) && through(probe.tip));
    let middle = probe.center_shown.unwrap();
    let point = POINT {
        x: middle.left + middle.width / 2,
        y: middle.top + middle.height / 2,
    };
    assert_eq!(unsafe { WindowFromPoint(point) }, stage.main);
    stage.right_click();
    assert_eq!(stage.hits(stage.main), THROUGH);
    assert!(through(probe.panel));
}

#[test]
fn only_ctrl_and_alt_over_the_panel_make_it_answer() {
    let stage = Stage::new();
    assert_eq!(stage.place(), stage.expected(stage.main, "A"));
    stage.point_at_panel();
    let keys = |ctrl, alt, shift| Keys { ctrl, alt, shift };
    for held in [
        keys(true, false, false),
        keys(false, true, false),
        keys(true, true, true),
    ] {
        stage.world.keys.set(held);
        assert!(stage.step().click_through);
        assert_eq!(stage.hits(stage.main), THROUGH);
    }
    let place = stage.place();
    stage.world.keys.set(CTRL_ALT);
    stage.point(place.left - 50, place.top);
    stage.step();
    assert_eq!(stage.hits(stage.main), THROUGH);

    stage.point_at_panel();
    assert!(stage.step().tip_shown.is_some());
    assert_eq!(stage.hits(stage.main), SOLID, "also between the icons");
    stage.world.keys.set(Keys::default());
    assert_eq!(stage.step().tip_shown, None);
    assert_eq!(stage.hits(stage.main), THROUGH);
    stage.right_click();
    assert!(!stage.probe().moving);
}

#[test]
fn the_panel_can_be_dragged_within_the_game_and_is_pinned_by_a_right_click() {
    let stage = Stage::new();
    stage.enter();
    assert_eq!(stage.hits(stage.main), SOLID);
    let before = stage.place();
    stage.drag(-300, -120);
    let after = stage.place();
    assert_eq!(
        after,
        Rect {
            left: before.left - 300,
            top: before.top - 120,
            ..before
        }
    );
    let stored = Store::open(&stage.app_data).settings();
    assert_eq!(stored.position, stage.shared.store.settings().position);
    assert_eq!(stage.expected(stage.main, "A"), after, "saved on release");

    let client = client_rect(stage.main).unwrap();
    stage.drag(-15_000, -15_000);
    assert_eq!(
        (stage.place().left, stage.place().top),
        (client.left, client.top)
    );
    stage.point_at_panel();
    stage.drag(20_000, 20_000);
    let corner = stage.place();
    assert_eq!(
        (corner.right(), corner.bottom()),
        (client.right(), client.bottom())
    );
    stage.right_click();
    assert!(!stage.probe().moving);
    assert_eq!(stage.hits(stage.main), THROUGH);
    assert_eq!(stage.place(), stage.expected(stage.main, "A"));
}

#[test]
fn moving_ends_by_itself_and_keys_still_count_meanwhile() {
    let stage = Stage::new();
    stage.enter();
    stage.key(F9);
    assert!(stage.left("A", "command").is_some());
    assert!(stage.after(14_900).moving);
    assert!(!stage.after(200).moving);
    assert_eq!(stage.hits(stage.main), THROUGH);

    stage.enter();
    let probe = stage.in_front(HWND(std::ptr::dangling_mut()));
    assert_eq!((probe.shown, probe.moving), (None, false));
    stage.in_front(stage.main);
    assert_eq!(stage.hits(stage.main), THROUGH);
}

#[test]
fn unlocking_in_the_settings_lasts_until_it_is_locked() {
    let stage = Stage::new();
    stage.shared.unlocked.store(true, Ordering::Release);
    stage.step();
    assert_eq!(stage.hits(stage.main), SOLID);
    assert!(stage.after(600_000).unlocked);
    stage.in_front(HWND(std::ptr::dangling_mut()));
    assert!(stage.in_front(stage.main).unlocked);
    assert_eq!(stage.hits(stage.main), SOLID);
    let told = stage.host.changed.load(Ordering::Relaxed);
    stage.point_at_panel();
    stage.right_click();
    assert!(!stage.probe().unlocked);
    assert!(!stage.shared.unlocked.load(Ordering::Acquire));
    assert_eq!(stage.host.changed.load(Ordering::Relaxed), told + 1);
    assert_eq!(stage.hits(stage.main), THROUGH);
    stage.shared.unlocked.store(true, Ordering::Release);
    stage.step();
    stage.shared.unlocked.store(false, Ordering::Release);
    assert!(stage.step().click_through);
}

#[test]
fn the_panel_follows_the_game_in_front() {
    let stage = Stage::new();
    let large = stage.place();
    stage.in_front(stage.small);
    let small = stage.place();
    assert_eq!(small, stage.expected(stage.small, "B"));
    assert!(small.width < large.width * 6 / 10);
    assert_eq!(stage.hits(stage.small), THROUGH);

    stage.in_front(stage.main);
    stage.move_window(stage.main, -8_900, -8_950);
    let moved = stage.step().shown.unwrap();
    assert_eq!((moved.left, moved.top), (large.left + 100, large.top + 50));
    stage.move_window(stage.probe().panel, moved.left + 77, moved.top + 33);
    stage.step();
    assert_eq!(
        window_rect(stage.probe().panel),
        Some(moved),
        "back in place"
    );
}

#[test]
fn a_chosen_window_keeps_the_panel_while_another_game_is_in_front() {
    let stage = Stage::new();
    for target in ["main", "A"] {
        stage.change(json!({ "target_window": target }));
        stage.in_front(stage.small);
        assert_eq!(stage.place(), stage.expected(stage.main, "A"), "{target}");
        stage.key(F9);
        assert_eq!(stage.left("A", "command"), None, "keys of the other game");
        assert_eq!(stage.left("B", "command"), None);
    }
    let place = json!({"h": "left", "base": "left", "v": "top", "x": 40, "y": 40});
    let place = super::place::Place::from_value(&place).unwrap();
    stage.shared.store.replace_place(|it| it.position = place);
    stage.move_window(stage.small, -9_000, -9_000);
    assert_eq!(stage.step().shown, None, "covered by the other game");
    stage.move_window(stage.small, -5_000, -9_000);
    assert!(stage.step().shown.is_some());
    assert_eq!(stage.hits(stage.main), THROUGH);

    // Not started from D2RHub: the title is all there is.
    stage.host.started.lock().clear();
    assert!(stage.after(600).shown.is_some());
    assert_eq!(stage.place().left, -9_000 + 40);
    unsafe { DestroyWindow(stage.main) }.unwrap();
    assert_eq!(stage.after(600).shown, None);
}

#[test]
fn a_skill_can_listen_to_one_window_only() {
    let stage = Stage::new();
    let mut listed = profiles();
    listed[0]["skills"][0]["window"] = json!("main");
    listed[0]["skills"][1]["window"] = json!("B");
    stage.change(json!({ "profiles": listed }));
    for key in [F9, F10] {
        stage.key(key);
    }
    assert!(stage.left("A", "command").is_some());
    assert_eq!(stage.left("A", "orders"), None);
    stage.in_front(stage.small);
    for key in [F9, F10] {
        stage.key(key);
    }
    assert_eq!(stage.left("B", "command"), None);
    assert!(stage.left("B", "orders").is_some());
}

#[test]
fn every_account_has_its_own_panel() {
    let stage = Stage::new();
    let wide = stage.place().width;
    stage.key(F9);
    stage.in_front(stage.small);
    let before = stage.place().width;
    stage.key(PAGE_DOWN);
    assert_eq!(stage.probe().shown_for.unwrap().profile, "b");
    assert!(stage.place().width < before);
    let stored = Store::open(&stage.app_data).settings();
    assert_eq!(stored.account_profiles["B"], "b", "written at once");
    stage.key(F9);
    assert!(stage.left("B", "fade").is_some());
    stage.in_front(stage.main);
    assert_eq!(stage.place().width, wide);
    assert_eq!(stage.probe().shown_for.unwrap().profile, "a");
    assert_eq!(stage.left("A", "command"), Some(100_000));

    let mut listed = profiles();
    for profile in listed.as_array_mut().unwrap() {
        profile["accounts"] = json!(["A"]);
    }
    stage.change(json!({ "profiles": listed }));
    assert!(stage.probe().shown.is_some());
    assert_eq!(stage.in_front(stage.small).shown, None, "none to use");
}

#[test]
fn a_cast_shows_on_the_account_it_is_sent_to() {
    let stage = Stage::new();
    let mut listed = profiles();
    // The barbarian's profile is for B alone; A plays with its own skill.
    listed[0]["accounts"] = json!(["B"]);
    listed[0]["skills"][1]["also"] = json!(["main"]);
    listed[1]["accounts"] = json!(["A"]);
    stage.change(json!({ "profiles": listed.clone() }));
    let before = stage.place();
    assert_eq!(stage.probe().shown_for.unwrap().profile, "b");

    stage.in_front(stage.small);
    stage.key(F10);
    stage.key(F11);
    assert_eq!(stage.left("A", "orders"), Some(100_000));
    assert_eq!(stage.left("A", "frozen"), None);
    stage.in_front(stage.main);
    let both = stage.place();
    assert!(both.width > before.width, "one more icon");
    assert_eq!(both.left + both.width, before.left + before.width);
    // Most of its own icon, without the edge next to the other one.
    let pixels = |at: Rect| {
        let bitmap = stage.probe().bitmap.unwrap();
        let (row, own) = (at.width as usize * 4, before.width as usize * 3);
        let rows = bitmap.pixels.chunks_exact(row);
        rows.flat_map(|row| row[row.len() - own..].to_vec())
            .collect::<Vec<_>>()
    };
    let own = pixels(both);

    // Flashing in the middle as well, and over at the end.
    assert!(stage.after(75_000).center_shown.is_some());
    assert_eq!(stage.after(25_000).shown, Some(before));
    assert!(own == pixels(before), "its own icons have not moved");
    assert_eq!(*stage.host.played.lock(), [""; 0], "no sound was chosen");

    // An account without any profile still sees it, on the shared place.
    listed[1]["accounts"] = json!(["B"]);
    listed[2]["accounts"] = json!(["B"]);
    stage
        .change(json!({"profiles": listed, "position_by": "profile", "look": {"show_name": true}}));
    assert_eq!(stage.step().shown, None);
    stage.in_front(stage.small);
    stage.key(F10);
    stage.in_front(stage.main);
    assert_eq!(stage.probe().shown_for.unwrap().profile, "");
    assert_eq!(stage.place(), before, "a single icon, no name");
    let without_keys = stage.probe().bitmap.unwrap().pixels;
    stage.change(json!({"look": {"show_key": true}}));
    let with_keys = stage.probe().bitmap.unwrap().pixels;
    assert!(without_keys == with_keys, "its key means nothing here");
    let shared = stage.shared.store.settings().position.clone();
    stage.enter();
    stage.drag(-60, -40);
    stage.right_click();
    let settings = stage.shared.store.settings();
    assert_ne!(settings.position, shared);
    assert_eq!(stage.place(), stage.expected(stage.main, "A"));
}

#[test]
fn a_skill_that_two_accounts_cast_has_one_icon() {
    let stage = Stage::new();
    let mut listed = profiles();
    listed[0]["accounts"] = json!(["B"]);
    listed[0]["skills"][1]["also"] = json!(["main"]);
    listed[1]["accounts"] = json!(["A"]);
    listed[1]["skills"][0] = json!({"id": "weapon", "skill": 149, "key": "F2", "seconds": 50});
    stage.change(json!({"profiles": listed, "look": {"show_key": true}}));
    let before = stage.place();
    stage.key(F2);
    stage.step();
    let own = stage.probe().bitmap.unwrap().pixels;

    stage.in_front(stage.small);
    stage.key(F10);
    stage.in_front(stage.main);
    assert_eq!(stage.place(), before, "no second icon");
    assert_eq!(stage.left("A", "weapon"), None);
    assert_eq!(stage.left("A", "orders"), Some(100_000));
    assert!(stage.probe().bitmap.unwrap().pixels != own, "its time");
    stage.after(50_000);
    assert_eq!(stage.left("A", "orders"), Some(50_000));
    stage.key(F2);
    stage.step();
    assert_eq!(stage.left("A", "orders"), None, "cast again by itself");
    assert_eq!(stage.left("A", "weapon"), Some(50_000));
    assert!(stage.probe().bitmap.unwrap().pixels == own);
}

#[test]
fn casts_reach_the_chosen_window_from_another_and_end_with_its_game() {
    let stage = Stage::new();
    let mut listed = profiles();
    listed[0]["skills"][1]["also"] = json!(["main", "gone"]);
    stage.change(json!({"profiles": listed, "target_window": "main"}));
    let connection = |local_port, created| Connection {
        local_port,
        remote_port: 443,
        remote: Address::v4([203, 0, 113, local_port as u8]),
        created,
    };
    let (lobby, game) = (connection(1, 1_000), connection(2, 2_000));
    let open = |connections: Vec<Connection>| {
        let mut known = stage.network.0.borrow_mut();
        known.insert(MAIN_GAME, Some(connections));
    };
    open(vec![lobby, game]);
    stage.in_front(stage.small);
    stage.key(F9);
    stage.key(F10);
    assert_eq!(stage.left("A", "orders"), Some(100_000));
    assert_eq!(stage.left("B", "orders"), None, "never to be seen there");
    assert_eq!(stage.left("A", "command"), None);
    stage.after(2_100);
    assert!(stage.left("A", "orders").is_some());
    open(vec![lobby]);
    stage.after(600);
    assert_eq!(stage.left("A", "orders"), None, "the main account left");
}

#[test]
fn positions_can_be_kept_for_every_account_or_profile() {
    let stage = Stage::new();
    stage.change(json!({"position_by": "account"}));
    let main = stage.place();
    stage.in_front(stage.small);
    let shared = stage.place();
    assert_eq!(shared, stage.expected(stage.small, "B"));
    stage.enter();
    stage.drag(120, 60);
    stage.right_click();
    let own = stage.place();
    assert_ne!(own, shared);
    stage.in_front(stage.main);
    assert_eq!(stage.place(), main, "the other account stays");
    stage.in_front(stage.small);
    assert_eq!(stage.place(), own);
    stage.change(json!({"position_by": "shared"}));
    assert_eq!(stage.place(), shared);
    stage.change(json!({"position_by": "account"}));
    assert_eq!(stage.place(), own, "still there");

    stage.change(json!({"position_by": "profile"}));
    stage.enter();
    stage.drag(-90, 0);
    stage.right_click();
    let settings = stage.shared.store.settings();
    let profile = settings.profiles[0].position.as_ref();
    assert!(profile.is_some_and(|own| *own != settings.position));
    let stored = Store::open(&stage.app_data).settings();
    assert_eq!(stored.to_value(), settings.to_value());
}

#[test]
fn keys_only_count_while_a_game_is_in_front_but_timers_go_on() {
    let stage = Stage::new();
    stage.key(F9);
    let other = HWND(std::ptr::dangling_mut());
    assert_eq!(stage.in_front(other).shown, None);
    stage.key(F10);
    stage.after(5_000);
    stage.in_front(stage.main);
    assert_eq!(stage.left("A", "command"), Some(95_000));
    assert_eq!(stage.left("A", "orders"), None);
}

#[test]
fn the_large_countdown_is_in_the_middle_of_the_shown_account() {
    let stage = Stage::new();
    stage.key(F9);
    assert_eq!(stage.after(89_900).center_shown, None);
    let shown = stage.after(200).center_shown.unwrap();
    let client = client_rect(stage.main).unwrap();
    let middle = (shown.left + shown.width / 2, shown.top + shown.height / 2);
    let wanted = f64::from(client.height) * 0.35;
    assert_eq!(shown.width, 80);
    assert!((middle.0 - client.left - client.width / 2).abs() <= 1);
    assert!((f64::from(middle.1 - client.top) - wanted).abs() <= 1.0);
    assert_eq!(*stage.host.played.lock(), ["command"]);
    assert_eq!(stage.in_front(stage.small).center_shown, None);
    assert!(stage.in_front(stage.main).center_shown.is_some());
    assert_eq!(stage.after(10_000).center_shown, None);
    assert_eq!(stage.host.played.lock().len(), 1);
}

#[test]
fn nothing_is_painted_unless_something_changes() {
    let stage = Stage::new();
    let before = stage.probe().draws;
    for _ in 0..90 {
        stage.after(33);
    }
    assert_eq!(stage.probe().draws, before);
    stage.key(F9);
    let before = stage.probe().draws;
    for _ in 0..30 {
        stage.after(33);
    }
    // 100 seconds take 720 steps, so about seven of them a second.
    let painted = stage.probe().draws - before;
    assert!((6..=9).contains(&painted), "{painted}");
}

#[test]
fn every_look_shows_at_once_and_ends_no_timer() {
    let stage = Stage::new();
    stage.key(F9);
    stage.after(3_000);
    let mut last = stage.probe().bitmap.unwrap();
    for (name, value) in [
        ("icon", json!(100)),
        ("effect", json!("bar")),
        ("effect", json!("none")),
        ("timer_font", json!(36)),
        ("timer_pos", json!("tl")),
        ("minutes", json!(true)),
        ("show_timer", json!(false)),
        ("show_key", json!(true)),
        ("key_font", json!(12)),
        ("key_pos", json!("bl")),
        ("show_name", json!(true)),
        ("background", json!(60)),
    ] {
        let probe = stage.change(json!({"look": { name: value }}));
        let bitmap = probe.bitmap.unwrap();
        let same = (last.width, last.height) == (bitmap.width, bitmap.height)
            && last.pixels == bitmap.pixels;
        assert!(!same, "{name}");
        last = bitmap;
        assert_eq!(stage.left("A", "command"), Some(97_000), "{name}");
    }
    let mut listed = profiles();
    listed[0]["per_row"] = json!(2);
    listed[0]["skills"][0]["seconds"] = json!(120);
    listed[0]["skills"].as_array_mut().unwrap().swap(0, 1);
    let width = stage.place().width;
    stage.change(json!({"profiles": listed, "next_key": "Num1", "follow_scale": false}));
    assert!(stage.place().width < width);
    assert_eq!(stage.left("A", "command"), Some(117_000));
}

#[test]
fn the_language_changes_at_once_and_timers_go_on() {
    let stage = Stage::new();
    stage.change(json!({"look": {"show_name": true}}));
    stage.key(F9);
    let mut pictures = Vec::new();
    for (code, language) in [
        ("zh-TW", Language::Traditional),
        ("zh-CN", Language::Simplified),
        ("en-US", Language::English),
    ] {
        project_language(code);
        let bitmap = stage.step().bitmap.unwrap();
        assert_eq!(Language::current(), language);
        assert!(!catalog::class_name("sor", language).is_empty());
        assert!(!pictures.contains(&bitmap.pixels), "{code}");
        pictures.push(bitmap.pixels);
        assert_eq!(stage.left("A", "command"), Some(100_000));
    }
    stage.world.keys.set(CTRL_ALT);
    stage.point_at_panel();
    let english = stage.step().tip_shown.unwrap();
    project_language("zh-TW");
    assert_ne!(stage.step().tip_shown.unwrap().width, english.width);
}

#[test]
fn the_settings_page_shows_the_profile_it_edits() {
    let stage = Stage::new();
    stage.key(F9);
    let hub = stage.world.hub;
    assert_eq!(stage.in_front(hub).shown, None);
    *stage.shared.preview.lock() = Some("b".to_string());
    let probe = stage.step();
    assert!(probe.shown.is_some());
    assert_eq!(probe.shown_for.unwrap().profile, "b");
    stage.key(F10);
    assert_eq!(stage.left("A", "orders"), None, "the hub is in front");
    let probe = stage.in_front(stage.main);
    assert_eq!(probe.shown_for.unwrap().profile, "a", "nothing was chosen");
    assert_eq!(stage.left("A", "command"), Some(100_000));
    *stage.shared.preview.lock() = Some("c".to_string());
    assert_eq!(stage.in_front(hub).shown, None, "no skills yet");
    stage.change(json!({"look": {"show_name": true}}));
    let only_name = stage.place();
    *stage.shared.preview.lock() = Some("b".to_string());
    assert!(only_name.height < stage.step().shown.unwrap().height / 2);
}

#[test]
fn leaving_a_game_clears_only_the_timers_of_its_window() {
    let stage = Stage::new();
    let connection = |local_port, created| Connection {
        local_port,
        remote_port: 443,
        remote: Address::v4([203, 0, 113, local_port as u8]),
        created,
    };
    let (lobby, game) = (connection(1, 1_000), connection(2, 2_000));
    let open = |pid: u32, connections: Option<Vec<Connection>>| {
        stage.network.0.borrow_mut().insert(pid, connections);
    };
    for (hwnd, pid) in [(stage.main, MAIN_GAME), (stage.small, SMALL_GAME)] {
        open(pid, Some(vec![lobby, game]));
        stage.in_front(hwnd);
        stage.key(F9);
        stage.key(F11);
    }
    stage.after(2_100);
    assert!(stage.left("A", "command").is_some());
    stage.network.1.set(true);
    stage.after(600);
    assert!(stage.left("A", "command").is_some(), "nothing was told");
    stage.network.1.set(false);
    stage.after(600);
    assert!(stage.left("A", "command").is_some());
    open(MAIN_GAME, Some(vec![lobby]));
    stage.after(600);
    assert_eq!(stage.left("A", "command"), None);
    assert!(stage.left("B", "command").is_some());
    open(SMALL_GAME, None);
    stage.after(600);
    assert_eq!(stage.left("B", "frozen"), None, "the game was closed");
}

/// The clock of the connections stands still here, at 1,000,000.
#[test]
fn the_next_game_clears_what_was_cast_before_it() {
    let stage = Stage::new();
    let connection = |local_port, created| Connection {
        local_port,
        remote_port: 443,
        remote: Address::v4([203, 0, 113, local_port as u8]),
        created,
    };
    let (lobby, unknown) = (connection(1, 1_000), connection(2, 2_000));
    let open = |connections: Vec<Connection>| {
        let mut known = stage.network.0.borrow_mut();
        known.insert(MAIN_GAME, Some(connections));
    };
    open(vec![lobby, unknown, connection(3, 3_000)]);
    stage.in_front(stage.main);
    stage.key(F9);
    stage.after(2_100);
    open(vec![lobby, unknown]);
    stage.after(8_000);
    assert!(stage.left("A", "command").is_some(), "it may go on");
    stage.key(F11);
    open(vec![lobby, unknown, connection(4, 994_000)]);
    stage.after(600);
    assert_eq!(stage.left("A", "command"), None);
    assert!(stage.left("A", "frozen").is_some(), "cast in the new game");
}

/// Switching to a game window that is kept on top puts it above the panel.
#[test]
fn the_panel_comes_back_above_a_game_that_is_kept_on_top() {
    let stage = Stage::new();
    let panel = stage.step().panel;
    for (old, pid) in [(stage.main, MAIN_GAME), (stage.small, SMALL_GAME)] {
        let game = create_window_on_top("Game", window_rect(old).unwrap());
        stage.world.games.borrow_mut().push(game);
        let key = game.0 as isize;
        stage.world.processes.borrow_mut().insert(key, pid);
        assert!(!windows_above(game).contains(&panel), "buried");
        stage.in_front(game);
        stage.after(1_000);
        assert!(windows_above(game).contains(&panel), "above again");
        let draws = stage.probe().draws;
        stage.after(1_000);
        assert_eq!(stage.probe().draws, draws, "nothing is painted for it");
        stage.in_front(old);
        let _ = unsafe { DestroyWindow(game) };
    }
}

#[test]
fn of_two_panels_only_the_uppermost_answers() {
    let stage = Stage::new();
    let place = stage.place();
    let other = create_window_on_top("Other", place);
    let panel = MovablePanel::new(other);
    stage.point_at_panel();
    stage.world.keys.set(CTRL_ALT);
    assert!(stage.step().click_through);
    assert!(panel.is_uppermost_at(stage.world.cursor.get()));
    let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
    unsafe { SetWindowPos(other, HWND_BOTTOM, 0, 0, 0, 0, flags) }.unwrap();
    assert!(!stage.step().click_through);
    assert!(!panel.is_uppermost_at(stage.world.cursor.get()));
    drop(panel);
    let _ = unsafe { DestroyWindow(other) };
    let other = create_window_on_top("Other", place);
    assert!(!stage.step().click_through, "just any window");
    let _ = unsafe { DestroyWindow(other) };
}

#[test]
fn everything_disappears_when_it_is_switched_off() {
    let stage = Stage::new();
    assert!(stage.probe().shown.is_some());
    stage.stop.store(true, Ordering::Release);
    let probe = stage.step();
    assert_eq!(
        (probe.shown, probe.center_shown, probe.tip_shown),
        (None, None, None)
    );
}

/// The sample settings that came with the design, as they were: the skills
/// have no identification yet.
const SAMPLE: &str = r#"{
 "version": 1, "enabled": true, "active": 0,
 "next_key": "PageDown", "prev_key": "PageUp", "clear_key": "", "clear_ignore": [],
 "clear_on_leave": true, "loose_modifiers": false, "follow_scale": true,
 "per_account": true, "account_profiles": {},
 "position_by": "shared", "account_positions": {}, "target_window": "",
 "position": { "h": "right", "base": "center", "v": "bottom", "x": 225, "y": 375 },
 "look": {
  "icon": 80, "effect": "radial",
  "show_timer": true, "timer_font": 24, "timer_pos": "br", "minutes": false,
  "show_key": true, "key_font": 24, "key_pos": "tl", "show_name": true, "background": 0
 },
 "profiles": [
  { "id": "p1", "name": "示範一", "class": "sor", "per_row": 10, "accounts": [], "position": null, "skills": [
   { "skill": 40, "key": "F1", "key2": "", "window": "", "group": 1, "seconds": 372, "warn": 10, "sound": 0, "volume": 20, "center": false },
   { "skill": 58, "key": "F2", "key2": "", "window": "", "group": 0, "seconds": 600, "warn": 10, "sound": 0, "volume": 20, "center": false },
   { "skill": 57, "key": "F3", "key2": "Shift+F3", "window": "", "group": 0, "seconds": 600, "warn": 10, "sound": 1, "volume": 20, "center": true } ] },
  { "id": "p2", "name": "示範二", "class": "ass", "per_row": 10, "accounts": [], "position": null, "skills": [
   { "skill": 258, "key": "F1", "key2": "", "window": "", "group": 1, "seconds": 348, "warn": 10, "sound": 0, "volume": 20, "center": false },
   { "skill": 270, "key": "Middle", "key2": "WheelUp", "window": "", "group": 0, "seconds": 15, "warn": 3, "sound": 0, "volume": 20, "center": false } ] }
 ]
}"#;

#[test]
fn a_settings_file_brings_both_profiles_with_it() {
    let stage = Stage::starting_with(Some(SAMPLE));
    let settings = stage.shared.store.settings();
    let skill = |profile: usize, index: usize| settings.profiles[profile].skills[index].id.clone();
    let first = stage.step();
    assert_eq!(first.shown_for.unwrap().profile, "p1");
    for key in [F1, F2, F3] {
        stage.key(key);
    }
    for (index, seconds) in [(0, 372), (1, 600), (2, 600)] {
        assert_eq!(stage.left("A", &skill(0, index)), Some(seconds * 1_000));
    }
    assert_eq!(stage.hits(stage.main), THROUGH);

    stage.key(PAGE_DOWN);
    let second = stage.probe();
    assert_eq!(second.shown_for.unwrap().profile, "p2");
    assert!(second.shown.unwrap().width < first.shown.unwrap().width);
    for (key, index, seconds) in [(F1, 0, 348), (MIDDLE, 1, 15), (WHEEL_UP, 1, 15)] {
        stage.key(key);
        assert_eq!(stage.left("A", &skill(1, index)), Some(seconds * 1_000));
    }
    assert_eq!(stage.hits(stage.main), THROUGH);
}

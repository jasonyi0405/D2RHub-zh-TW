//! Checks of the bar with the real mouse, keyboard and foreground window on
//! stand-in games. They take over the mouse for about a minute and a half, so
//! they never run by default:
//!
//! `cargo test --lib tz_bar_live -- --ignored --test-threads=1 --nocapture`

use super::settings::Store;
use super::sound::{Playing, Speech};
use super::source::{Feed, Fetcher, Internet, Origin, Server};
use super::window;
use super::zones::{Zone, ZoneNames};
use super::{Shared, TzBarHost};
use crate::capabilities::game_overlay::finder::RealDesktop;
use crate::capabilities::game_overlay::{project_language, Language};
use crate::capabilities::room_automation_runtime::float_button_live_tests::{
    capture, click, mouse, owner_at, pause, wait, Checks, Game,
};
use parking_lot::Mutex;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, mouse_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, VIRTUAL_KEY,
    VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowLongPtrW, GetWindowRect, IsIconic, IsWindowVisible, SetCursorPos,
    SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_TRANSPARENT,
};

#[derive(Default)]
struct Silent(Arc<AtomicUsize>);

impl TzBarHost for Silent {
    fn changed(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
    fn play(&self, _: Option<Speech>) -> Option<Playing> {
        None
    }
}

/// The real window thread and the real desktop, with data made here.
struct Rig {
    shared: Arc<Shared>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Rig {
    fn new(root: &Path) -> Self {
        project_language("zh-TW");
        let now = super::unix_now();
        let zone = |codes: &[&str], start: i64| Zone {
            names: ZoneNames::Codes(codes.iter().map(|code| code.to_string()).collect()),
            start,
            end: start + 1799,
        };
        let feed = Feed {
            zones: vec![
                zone(&["Tristram", "Catacombs"], now - 600),
                zone(&["Blood_Moor", "Den_of_Evil"], now + 1200),
            ],
            origin: Some(Origin::Public),
            updated_at: Some(now),
            ..Feed::default()
        };
        let shared = Arc::new(Shared {
            store: Store::open(root).unwrap(),
            feed: Mutex::new((feed, 1)),
            unlocked: AtomicBool::new(false),
            preview: AtomicBool::new(false),
            host: Box::<Silent>::default(),
        });
        let stop = Arc::new(AtomicBool::new(false));
        let (window_shared, window_stop) = (shared.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            window::run(window_shared, Box::new(RealDesktop::new()), window_stop).unwrap();
        });
        Self {
            shared,
            stop,
            thread: Some(thread),
        }
    }

    fn unlocked(&self) -> bool {
        self.shared.unlocked.load(Ordering::Acquire)
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        project_language("zh-CN");
    }
}

fn bar() -> Option<HWND> {
    unsafe { FindWindowW(w!("D2RHubTzBar"), None) }.ok()
}

fn is_shown() -> bool {
    bar().is_some_and(|bar| unsafe { IsWindowVisible(bar) }.as_bool())
}

fn tip_is_shown() -> bool {
    unsafe { FindWindowW(w!("D2RHubTzBarTip"), None) }
        .is_ok_and(|tip| unsafe { IsWindowVisible(tip) }.as_bool())
}

fn passes_through() -> bool {
    bar().is_some_and(|bar| {
        let style = unsafe { GetWindowLongPtrW(bar, GWL_EXSTYLE) };
        style as u32 & WS_EX_TRANSPARENT.0 != 0
    })
}

/// Left, top, width and height; zeros while there is no window.
fn place() -> [i32; 4] {
    let mut rect = RECT::default();
    if let Some(bar) = bar() {
        let _ = unsafe { GetWindowRect(bar, &mut rect) };
    }
    [
        rect.left,
        rect.top,
        rect.right - rect.left,
        rect.bottom - rect.top,
    ]
}

fn middle() -> (i32, i32) {
    let [left, top, width, height] = place();
    (left + width / 2, top + height / 2)
}

/// Of 60 points over the texts and the progress line: how many reach the bar
/// and how many the game.
fn hits(game: &Game) -> (usize, usize) {
    let [left, top, width, height] = place();
    let bar = bar().unwrap_or_default();
    let (mut own, mut below) = (0, 0);
    for row in 0..5 {
        for column in 0..12 {
            let owner = owner_at((
                left + 7 + column * (width - 15) / 11,
                top + 7 + row * (height - 15) / 4,
            ));
            own += usize::from(owner == bar);
            below += usize::from(owner == game.hwnd());
        }
    }
    (own, below)
}

/// Points on the letters and the progress line, found while the bar does not
/// let the mouse through: its empty parts never catch the mouse. Returns how
/// many there are and how many of the same points reach the game normally.
fn drawn_points(game: &Game) -> (usize, usize) {
    let [left, top, width, height] = place();
    let bar = bar().unwrap();
    let mut points = Vec::new();
    unsafe {
        let style = GetWindowLongPtrW(bar, GWL_EXSTYLE);
        SetWindowLongPtrW(bar, GWL_EXSTYLE, style & !(WS_EX_TRANSPARENT.0 as isize));
        for y in (top..top + height).step_by(3) {
            for x in (left..left + width).step_by(5) {
                if owner_at((x, y)) == bar {
                    points.push((x, y));
                }
            }
        }
        SetWindowLongPtrW(bar, GWL_EXSTYLE, style);
    }
    let through = points
        .iter()
        .filter(|point| owner_at(**point) == game.hwnd());
    (points.len(), through.count())
}

fn lets_everything_through(checks: &mut Checks, when: &str, game: &Game) {
    let (drawn, through) = drawn_points(game);
    let all = hits(game);
    checks.check(
        &format!("{when}：不穿透時打得到追蹤條的 {drawn} 個點，穿透時 {through} 個都是遊戲；整塊 60 個點 {all:?}"),
        drawn >= 40 && through == drawn && all == THROUGH,
    );
}

const THROUGH: (usize, usize) = (0, 60);

fn key(key: VIRTUAL_KEY, up: bool) {
    let flags = if up {
        KEYEVENTF_KEYUP
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    unsafe { keybd_event(key.0 as u8, 0, flags, 0) };
}

/// Holds keys while something is done. They are let go even if it panics.
struct Held(Vec<VIRTUAL_KEY>);

impl Held {
    fn new(keys: &[VIRTUAL_KEY]) -> Self {
        for held in keys {
            key(*held, false);
        }
        pause(120);
        Self(keys.to_vec())
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        for held in self.0.iter().rev() {
            key(*held, true);
        }
        pause(60);
    }
}

fn point_at(point: (i32, i32)) {
    let _ = unsafe { SetCursorPos(point.0, point.1) };
    pause(100);
}

fn drag(from: (i32, i32), to: (i32, i32)) {
    point_at(from);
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

fn right_click(point: (i32, i32)) {
    click(point, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP);
}

/// What the game noticed of clicks and focus.
fn noticed(game: &Game) -> [usize; 6] {
    [
        "left",
        "right",
        "wheel",
        "activate 0",
        "killfocus",
        "size 1",
    ]
    .map(|name| game.events(name))
}

#[test]
#[ignore = "moves the mouse and switches windows"]
fn tz_bar_live_1_pass_through_and_switching() {
    let mut checks = Checks::begin("TZ 追蹤條：穿透、焦點與切換視窗");
    let root = checks.root();
    // The right edges of both windows are on a 1920x1080 screen.
    let large = Game::start_as(&root, "D2R.exe", "large", [-1920, 0, 3840, 2018], true, -4);
    let small = Game::start_as(&root, "D2R.exe", "small", [0, 0, 1920, 1083], true, -4);
    let other = Game::start(&root, "OtherProgram.exe", "other", [100, 700, 300, 200]);
    let rig = Rig::new(&root);

    small.to_front();
    checks.check("遊戲在前景時顯示", wait(1_500, is_shown));
    pause(200);
    let before = noticed(&small);
    let [left, top, width, height] = place();
    capture(
        "tz-1-平常",
        [left - 40, top.max(0), width + 80, height + 60],
    );
    lets_everything_through(&mut checks, "平常", &small);

    let spots = [
        middle(),
        (left + 20, top + height / 2),
        (left + width - 20, top + height / 2),
        (left + width / 2, top + height - 4),
    ];
    for spot in spots {
        click(spot, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP);
        right_click(spot);
        unsafe { mouse_event(MOUSEEVENTF_WHEEL, 0, 0, 120, 0) };
        pause(60);
    }
    let after = noticed(&small);
    checks.check(
        "4 個位置的左鍵、右鍵、滾輪遊戲都收到",
        [0, 1, 2].map(|kind| after[kind] - before[kind]) == [4, 4, 4],
    );
    checks.check(
        "遊戲一直在前景，沒有失去焦點也沒有縮小",
        small.is_front() && after[3..] == before[3..],
    );

    // Distances to the right and upper edge in heights of the window. The size
    // follows the font size steps instead, which the other tests check.
    let measure = |game: &Game| {
        game.to_front();
        pause(400);
        let [left, top, width, _] = game.client();
        let [x, y, w, _] = place();
        let unit = game.unit();
        [
            f64::from(left + width - x - w) / unit,
            f64::from(y - top) / unit,
        ]
    };
    let (on_small, on_large) = (measure(&small), measure(&large));
    checks.check(
        &format!("兩個視窗上的相對位置相同：{on_small:.1?} 與 {on_large:.1?}"),
        // One pixel is two units on the smaller window.
        on_small
            .iter()
            .zip(on_large)
            .all(|(small, large)| (small - large).abs() <= 2.0),
    );
    let mut slowest = 0;
    let wanted = [&small, &large].map(|game| {
        game.to_front();
        pause(400);
        place()
    });
    for _ in 0..4 {
        for (index, game) in [&small, &large].into_iter().enumerate() {
            game.to_front();
            let started = Instant::now();
            let settled = wait(1_000, || is_shown() && place() == wanted[index]);
            let elapsed = started.elapsed().as_millis();
            slowest = slowest.max(if settled { elapsed } else { 9_999 });
        }
    }
    checks.check(&format!("切換視窗最慢 {slowest} 毫秒到位"), slowest <= 200);
    lets_everything_through(&mut checks, "大視窗", &large);

    other.to_front();
    checks.check("切到其他程式時隱藏", wait(500, || !is_shown()));
    small.to_front();
    checks.check("回到遊戲又顯示", wait(500, is_shown));
    drop(rig);
    checks.check("停止後視窗消失", bar().is_none());
    checks.finish();
}

#[test]
#[ignore = "moves the mouse and switches windows"]
fn tz_bar_live_2_moving_in_the_game() {
    let mut checks = Checks::begin("TZ 追蹤條：在遊戲裡移動");
    let root = checks.root();
    let game = Game::start(&root, "D2R.exe", "main", [200, 60, 1500, 844]);
    let other = Game::start(&root, "OtherProgram.exe", "other", [100, 780, 300, 160]);
    let rig = Rig::new(&root);
    game.to_front();
    checks.check("遊戲在前景時顯示", wait(1_500, is_shown));
    pause(200);
    let start = place();
    let quiet = noticed(&game);

    point_at(middle());
    for (keys, name) in [
        (vec![VK_CONTROL], "只按 Ctrl"),
        (vec![VK_CONTROL, VK_MENU, VK_SHIFT], "Ctrl+Alt+Shift"),
    ] {
        let _held = Held::new(&keys);
        checks.check(&format!("{name}：維持穿透"), passes_through());
    }
    {
        // Alt on its own would open a stand-in window's menu, so Ctrl is let go last.
        let _held = Held::new(&[VK_CONTROL, VK_MENU]);
        checks.check("Ctrl+Alt 停在追蹤條上：可以點", !passes_through());
        key(VK_CONTROL, true);
        pause(120);
        checks.check("只剩 Alt：恢復穿透", passes_through());
        key(VK_CONTROL, false);
        pause(120);
        point_at((start[0] + 40, start[1] + 300));
        checks.check("Ctrl+Alt 但滑鼠不在追蹤條上：維持穿透", passes_through());
    }
    checks.check("放開後維持穿透", passes_through() && !rig.unlocked());

    let from = middle();
    {
        point_at(from);
        let _held = Held::new(&[VK_CONTROL, VK_MENU]);
        right_click(from);
    }
    checks.check(
        "Ctrl+Alt 加右鍵進入移動模式，並顯示說明",
        !passes_through() && wait(500, tip_is_shown),
    );
    let [left, top, width, height] = start;
    capture(
        "tz-2-移動模式",
        [left - 40, top.max(0), width + 80, height + 160],
    );
    let to = (from.0 - 260, from.1 + 230);
    drag(from, to);
    let moved = place();
    checks.check(
        "拖到哪就在哪",
        [moved[0] - start[0], moved[1] - start[1]] == [-260, 230] && moved[2..] == start[2..],
    );
    right_click(to);
    checks.check(
        "再按右鍵固定，說明消失，恢復穿透",
        wait(500, || passes_through() && !tip_is_shown()) && hits(&game) == THROUGH,
    );
    lets_everything_through(&mut checks, "在遊戲裡移動再固定後", &game);
    checks.check(
        "過程中遊戲沒有收到點擊，也沒有失去焦點",
        noticed(&game) == quiet && game.is_front(),
    );
    checks.check("遊戲沒有縮小", !unsafe { IsIconic(game.hwnd()) }.as_bool());
    click(to, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP);
    checks.check(
        "固定後的點擊又交給遊戲",
        wait(500, || game.events("left") == quiet[0] + 1),
    );

    rig.shared.unlocked.store(true, Ordering::Release);
    checks.check(
        "取消勾選「鎖定位置」後可以拖",
        wait(500, || !passes_through()),
    );
    drag(middle(), (5_000, 5_000));
    let [x, y, w, h] = place();
    let [left, top, width, height] = game.client();
    checks.check(
        "拖不出遊戲視窗",
        x >= left && y >= top && x + w <= left + width && y + h <= top + height,
    );
    drag(middle(), to);
    right_click(middle());
    checks.check(
        "右鍵固定後勾選框同步，恢復穿透",
        wait(500, || !rig.unlocked() && passes_through()),
    );
    lets_everything_through(&mut checks, "解鎖再鎖定後", &game);

    let kept = place();
    drop(rig);
    let rig = Rig::new(&root);
    checks.check(
        "重開後在同一個位置，而且是鎖定的",
        wait(1_500, || is_shown() && place() == kept) && passes_through() && !rig.unlocked(),
    );
    {
        point_at(middle());
        let _held = Held::new(&[VK_CONTROL, VK_MENU]);
        right_click(middle());
    }
    checks.check("又進入移動模式", !passes_through());
    other.to_front();
    pause(300);
    game.to_front();
    checks.check(
        "移動中切到其他程式會自動固定",
        wait(800, || is_shown() && passes_through()),
    );
    let mut by_itself = false;
    for _ in 0..3 {
        {
            point_at(middle());
            let _held = Held::new(&[VK_CONTROL, VK_MENU]);
            right_click(middle());
        }
        let [left, top, ..] = game.client();
        point_at((left + 30, top + 600));
        if passes_through() {
            continue;
        }
        pause(13_500);
        let early = passes_through();
        by_itself = !early && wait(2_500, passes_through);
        if by_itself {
            break;
        }
        println!("有人動了滑鼠，重測這一項");
    }
    checks.check("15 秒沒有動作會自動固定", by_itself);
    checks.finish();
}

/// One look at each real source, as the running program does it. No Token.
#[test]
#[ignore = "needs the internet"]
fn tz_bar_live_3_real_sources() {
    let transport = Internet::new(Arc::new(AtomicBool::new(false)));
    for (server, language) in [
        (Server::Cn, Language::Simplified),
        (Server::International, Language::Traditional),
    ] {
        let now = super::unix_now();
        let mut fetcher = Fetcher::default();
        fetcher.follow(server, 0);
        let started = Instant::now();
        fetcher.fetch(&transport, &super::settings::Entry::Empty, now);
        let feed = fetcher.feed();
        println!(
            "{server:?}：{} 毫秒，{} 筆，來源 {:?}，錯誤 {:?}",
            started.elapsed().as_millis(),
            feed.zones.len(),
            feed.origin,
            feed.error
        );
        let favorites = super::zones::Favorites::new(&[]);
        let content = window::content(feed, now, &favorites, language);
        println!(
            "  {} {}｜{} {}｜{} {}",
            content.remaining.label,
            content.remaining.value,
            content.current.label,
            content.current.value,
            content.next.label,
            content.next.value
        );
        assert!(feed.error.is_none() && feed.pick(now).current.is_some());
    }
}

/// Speaks one short sentence, quietly, to see that the Windows voice works.
#[test]
#[ignore = "makes a sound"]
fn tz_bar_live_4_sound() {
    for (language, text) in [
        (Language::Traditional, "最愛場景混沌魔殿，已經開始"),
        (
            Language::English,
            "Favorite zone Chaos Sanctuary has started",
        ),
    ] {
        let started = Instant::now();
        let playing = Playing::start(
            true,
            Some(Speech {
                text: text.to_string(),
                language,
                volume: 30,
            }),
        )
        .unwrap();
        assert!(wait(15_000, || playing.is_over()));
        let elapsed = started.elapsed().as_millis();
        println!("{language:?}：{elapsed} 毫秒");
        // The chime alone takes 0.8 seconds; a failed voice ends right after it.
        assert!(elapsed > 1_800);
    }
}

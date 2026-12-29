//! The panel's own thread: hears about keys, counts, and paints the panel on
//! the game. The mouse passes through and the game keeps the focus.

use super::keys::{Press, Shortcut};
use super::leave::{self, Change, Connection, LeaveDetector};
use super::place::Place;
use super::render::{Cell, Layout, Painter};
use super::settings::{Profile, ProfileFields, Settings, Skill};
use super::sound::{Player, Reminder};
use super::ticker::Ticker;
use super::timers::{flash_is_on, Event, Gamer, Timers};
use super::{catalog, look, Shared, SkillTimerHost, LOG_MODULE};
use crate::capabilities::game_overlay::finder::{Desktop, Found, GameFinder, Hidden, Target};
use crate::capabilities::game_overlay::geometry::{tip_origin, Rect};
use crate::capabilities::game_overlay::mover::{Mover, Tip};
use crate::capabilities::game_overlay::paint::{self, Bitmap};
use crate::capabilities::game_overlay::window::{
    describe, process_is_running, release_capture, Layer, MovablePanel,
};
use crate::capabilities::game_overlay::Language;
use crate::input_listener::{is_capturing_shortcut, set_key_window, KeyMessage, KEY_MESSAGE};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, LoadCursorW, PostQuitMessage, SendMessageW, SetCursor,
    IDC_SIZEALL, MA_NOACTIVATE, WM_CAPTURECHANGED, WM_DPICHANGED, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR,
    WM_TIMER,
};

const PANEL_CLASS: PCWSTR = w!("D2RHubSkillTimer");
const CENTER_CLASS: PCWSTR = w!("D2RHubSkillTimerCenter");
const TIP_CLASS: PCWSTR = w!("D2RHubSkillTimerTip");

/// Thirty times a second.
const TICK: Duration = Duration::from_micros(33_333);
/// How long an answer of D2RHub about accounts and processes is good for.
const ACCOUNTS_TTL_MS: u64 = 500;
const CONNECTIONS_BUSY_MS: u64 = 500;
const CONNECTIONS_IDLE_MS: u64 = 2_000;
/// The panel's place is logged again once it stayed elsewhere for this long.
const PLACE_SETTLED_MS: u64 = 1_000;

thread_local! {
    static PANEL: RefCell<Option<PanelWindow>> = const { RefCell::new(None) };
}

/// The connections of the games. Tests make them up.
pub(super) trait Network {
    /// `None` if they could not be asked for.
    fn connections(&mut self, pids: &[u32]) -> Option<Vec<(u32, Connection)>>;
    fn is_running(&mut self, pid: u32) -> bool;
    /// Now, on the clock the connections are stamped with.
    fn time(&self) -> i64;
}

pub(super) struct RealNetwork;

impl Network for RealNetwork {
    fn connections(&mut self, pids: &[u32]) -> Option<Vec<(u32, Connection)>> {
        leave::open_connections(pids)
    }

    fn is_running(&mut self, pid: u32) -> bool {
        process_is_running(pid)
    }

    fn time(&self) -> i64 {
        leave::system_time()
    }
}

pub(super) fn run(
    shared: Arc<Shared>,
    desktop: Box<dyn Desktop>,
    network: Box<dyn Network>,
    stop: Arc<AtomicBool>,
) -> Result<(), String> {
    let hwnd = open(shared, desktop, network, stop)?;
    super::log("INFO", "技能倒计时已启动");
    let result = Ticker::new(TICK).and_then(|ticker| {
        set_key_window(Some(hwnd));
        let result = ticker.run(|| {
            unsafe { SendMessageW(hwnd, WM_TIMER, WPARAM(1), LPARAM(0)) };
        });
        set_key_window(None);
        result
    });
    close();
    super::log("INFO", "技能倒计时已移除");
    result
}

/// Creates the windows on this thread. Messages reach them through `PANEL`.
pub(super) fn open(
    shared: Arc<Shared>,
    desktop: Box<dyn Desktop>,
    network: Box<dyn Network>,
    stop: Arc<AtomicBool>,
) -> Result<HWND, String> {
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let mut painter = Painter::new()?;
    let (digits, cjk) = painter.chosen_faces();
    super::log("INFO", &format!("使用的字体：数字 {digits}，中文 {cjk}"));
    let panel = Layer::create(PANEL_CLASS, Some(window_proc), true)?;
    let center = Layer::create(CENTER_CLASS, Some(window_proc), true)?;
    let tip = Layer::create(TIP_CLASS, Some(window_proc), true)?;
    let hwnd = panel.hwnd;
    let (settings, placement) = shared.store.placement();
    PANEL.set(Some(PanelWindow {
        shared,
        desktop,
        network,
        stop,
        painter,
        movable: MovablePanel::new(hwnd),
        panel,
        center,
        tip,
        finder: GameFinder::default(),
        mover: Mover::default(),
        settings,
        placement,
        dragged: None,
        timers: Timers::default(),
        leaves: LeaveDetector::default(),
        games: Vec::new(),
        connections_at: None,
        known: Known::default(),
        player: Player::default(),
        painted: None,
        center_painted: None,
        tip_shown: None,
        shown_for: None,
        logged: None,
        place_changed: None,
        paint_failed: false,
        draws: 0,
    }));
    Ok(hwnd)
}

pub(super) fn close() {
    if let Some(window) = PANEL.take() {
        for layer in [&window.tip, &window.center, &window.panel] {
            let _ = unsafe { DestroyWindow(layer.hwnd) };
        }
    }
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
        PANEL.with(|slot| {
            let mut slot = slot.try_borrow_mut().ok()?;
            let window = slot.as_mut()?;
            if window.panel.hwnd != hwnd {
                return None;
            }
            if message == KEY_MESSAGE {
                window.key(KeyMessage::unpack(wparam, lparam));
                return Some(LRESULT(0));
            }
            window.handle(message)
        })
    }));
    match handled {
        Ok(Some(result)) => result,
        Ok(None) => DefWindowProcW(hwnd, message, wparam, lparam),
        Err(_) => {
            crate::logger::log_msg("ERROR", LOG_MODULE, "处理消息时异常，已停止");
            PostQuitMessage(1);
            LRESULT(0)
        }
    }
}

/// What D2RHub knows about accounts, asked for again every half second.
#[derive(Default)]
struct Known {
    accounts: HashMap<u32, (String, u64)>,
    targets: HashMap<String, (Option<Target>, u64)>,
}

impl Known {
    /// Empty for a game that was not started from D2RHub.
    fn account(&mut self, shared: &Shared, pid: u32, now: u64) -> String {
        self.accounts
            .retain(|_, (_, at)| now.saturating_sub(*at) < ACCOUNTS_TTL_MS);
        let (account, _) = self.accounts.entry(pid).or_insert_with(|| {
            let account = shared.host.account_of(pid).unwrap_or_default();
            (account, now)
        });
        account.clone()
    }

    /// The window of a setting: `main` or an account. Going by the title is
    /// only for a game D2RHub did not start.
    fn target(&mut self, shared: &Shared, wanted: &str, now: u64) -> Option<Target> {
        self.targets
            .retain(|_, (_, at)| now.saturating_sub(*at) < ACCOUNTS_TTL_MS);
        let (target, _) = self
            .targets
            .entry(wanted.to_string())
            .or_insert_with(|| (find_target(shared, wanted), now));
        target.clone()
    }
}

fn find_target(shared: &Shared, wanted: &str) -> Option<Target> {
    let host = shared.host.as_ref();
    let account = named_account(host, wanted)?;
    host.process_of(&account)
        .map(Target::Process)
        .or_else(|| host.title_of(&account).map(Target::Title))
}

/// The account of a setting: `main` is whichever that is now.
fn named_account(host: &dyn SkillTimerHost, wanted: &str) -> Option<String> {
    match wanted {
        super::MAIN_ACCOUNT => host.main_account(),
        account => Some(account.to_string()),
    }
}

/// Who sees the timer of a skill besides the one who cast it. Only games that
/// D2RHub started can be told apart.
fn receivers(host: &dyn SkillTimerHost, skill: &Skill) -> Vec<Gamer> {
    let gamer = |wanted: &String| {
        let account = named_account(host, wanted)?;
        let game = host.process_of(&account)?;
        Some(Gamer { account, game })
    };
    skill.also.iter().filter_map(gamer).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reason {
    Window(Hidden),
    NoProfile,
    NoSkills,
}

impl Reason {
    fn describe(self) -> &'static str {
        match self {
            Self::Window(hidden) => hidden.describe(),
            Self::NoProfile => "没有可以使用的配置",
            Self::NoSkills => "配置里没有技能",
        }
    }
}

/// One icon of the panel.
#[derive(Clone, Copy)]
struct Icon<'a> {
    /// The skill whose timer it shows.
    skill: &'a Skill,
    /// The account's own skill, if it has it: other keys mean nothing here.
    own: Option<&'a Skill>,
}

/// What the panel is about.
struct Content<'a> {
    account: &'a str,
    /// Empty while the account has none.
    profile: &'a str,
    icons: Vec<Icon<'a>>,
}

/// Whose panel is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ShownFor {
    pub account: String,
    pub profile: String,
}

pub(super) struct PanelWindow {
    shared: Arc<Shared>,
    desktop: Box<dyn Desktop>,
    network: Box<dyn Network>,
    stop: Arc<AtomicBool>,
    painter: Painter,
    panel: Layer,
    movable: MovablePanel,
    center: Layer,
    tip: Layer,
    finder: GameFinder,
    mover: Mover,
    settings: Arc<Settings>,
    placement: u64,
    /// Where the panel is while it is being dragged; stored on release.
    dragged: Option<Place>,
    timers: Timers,
    leaves: LeaveDetector,
    /// Processes of the game windows that have been in front.
    games: Vec<u32>,
    connections_at: Option<u64>,
    known: Known,
    player: Player,
    painted: Option<Bitmap>,
    center_painted: Option<Bitmap>,
    tip_shown: Option<(Tip, Language, Rect)>,
    shown_for: Option<ShownFor>,
    logged: Option<Result<(Rect, i32), Reason>>,
    place_changed: Option<((Rect, i32), u64)>,
    paint_failed: bool,
    draws: u64,
}

impl PanelWindow {
    fn handle(&mut self, message: u32) -> Option<LRESULT> {
        let now = self.desktop.clock();
        match message {
            WM_TIMER => self.step(),
            WM_MOUSEMOVE => {
                // The place when the message was created: handling may lag.
                if self.mover.drag(now, self.desktop.event_cursor()) {
                    self.step();
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                if let Some(panel) = self.panel.shown {
                    let cursor = self.desktop.event_cursor();
                    if self.mover.left_down(now, cursor, &panel, 0.0) {
                        unsafe { SetCapture(self.panel.hwnd) };
                    }
                }
            }
            WM_LBUTTONUP => {
                self.end_drag();
                self.step();
            }
            WM_CAPTURECHANGED => self.end_drag(),
            WM_RBUTTONDOWN => {
                if self.mover.right_down(now) {
                    super::log("INFO", "进入移动模式");
                }
                self.step();
            }
            WM_RBUTTONUP => {
                self.end_drag();
                if self.mover.right_up() {
                    self.pinned("按下右键");
                }
                self.step();
            }
            WM_SETCURSOR => unsafe {
                if let Ok(shape) = LoadCursorW(None, IDC_SIZEALL) {
                    SetCursor(shape);
                }
                return Some(LRESULT(1));
            },
            _ => return None,
        }
        self.save();
        Some(LRESULT(0))
    }

    /// Writes changes made in the game. The picture has already followed.
    fn save(&self) {
        if let Err(error) = self.shared.store.save() {
            super::log("WARN", &error);
        }
    }

    /// Something was pressed or released, whatever window was in front.
    pub(super) fn key(&mut self, message: KeyMessage) {
        if !message.down {
            self.timers.release(message.code);
            return;
        }
        let front = message.foreground;
        if is_capturing_shortcut() || front.is_invalid() || !self.desktop.is_game(front) {
            return;
        }
        self.follow_settings();
        let now = self.desktop.clock();
        let settings = self.settings.clone();
        let is_shown = self.is_wanted(front, &settings.target_window, now);
        let game = self.desktop.process(front);
        let account = self.known.account(&self.shared, game, now);
        let mut windows: HashMap<&str, bool> = HashMap::new();
        if let Some(profile) = settings.profile_for(&account) {
            for skill in &profile.skills {
                if !windows.contains_key(skill.window.as_str()) {
                    let wanted = self.is_wanted(front, &skill.window, now);
                    windows.insert(&skill.window, wanted);
                }
            }
        }
        let press = Press {
            code: message.code,
            modifiers: message.modifiers,
        };
        let accepts = |skill: &Skill| windows.get(skill.window.as_str()).copied().unwrap_or(true);
        let others = |skill: &Skill| receivers(self.shared.host.as_ref(), skill);
        let (gamer, now) = (Gamer { account, game }, now as i64);
        let events = if is_shown {
            self.timers
                .press(&settings, press, &gamer, accepts, others, now)
        } else {
            self.timers
                .press_unseen(&settings, press, &gamer, accepts, others, now)
        };
        if !events.is_empty() {
            self.handle_events(events);
            self.step();
            self.save();
        }
    }

    /// Whether a window is the one of a setting; empty means any game.
    fn is_wanted(&mut self, hwnd: HWND, wanted: &str, now: u64) -> bool {
        wanted.is_empty()
            || self
                .known
                .target(&self.shared, wanted, now)
                .is_some_and(|target| target.is(self.desktop.as_ref(), hwnd))
    }

    fn handle_events(&mut self, events: impl IntoIterator<Item = Event>) {
        for event in events {
            match event {
                Event::Started { skill, seconds } => super::log(
                    "INFO",
                    &format!(
                        "开始倒数：{}（{seconds} 秒）",
                        catalog::skill_name(skill, Language::current())
                    ),
                ),
                Event::Sent { skill, count } => super::log(
                    "INFO",
                    &format!(
                        "同时在另外 {count} 个账号开始倒数：{}",
                        catalog::skill_name(skill, Language::current())
                    ),
                ),
                Event::Cleared { count, why } => {
                    super::log("INFO", &format!("清除 {count} 个倒数：{}", why.describe()));
                }
                Event::Switched { account, index } => {
                    super::log("INFO", &format!("切换到第 {} 个配置", index + 1));
                    self.shared
                        .store
                        .change_in_memory(|settings| settings.choose(&account, index));
                    self.settings = self.shared.store.settings();
                    self.shared.host.changed();
                }
                Event::Warned { id } => {
                    let skills = self.settings.profiles.iter().flat_map(|it| &it.skills);
                    let reminder = skills.filter(|skill| skill.id == id).find_map(Reminder::of);
                    if let Some(reminder) = reminder {
                        self.shared.host.play(&mut self.player, &id, reminder);
                    }
                }
            }
        }
    }

    /// Brings the windows in line with the game, the settings and the time.
    pub(super) fn step(&mut self) {
        if self.stop.load(Ordering::Acquire) {
            self.end_drag();
            for layer in [&mut self.panel, &mut self.center, &mut self.tip] {
                layer.hide();
            }
            unsafe { PostQuitMessage(0) };
            return;
        }
        let now = self.desktop.clock();
        self.follow_settings();
        self.notice_leaving(now);
        let events = self.timers.tick(&self.settings, now as i64);
        self.handle_events(events);
        if self.mover.timed_out(now) {
            self.mover.pin();
            self.pinned("15 秒没有操作");
        }

        match self.find(now).and_then(|found| self.appear(&found, now)) {
            Ok(()) => self.log_shown(now),
            Err(reason) => self.disappear(reason),
        }
    }

    fn find(&mut self, now: u64) -> Result<Found, Reason> {
        let preview = self.shared.preview.lock().is_some() || self.mover.is_unlocked();
        let settings = self.settings.clone();
        let target = match settings.target_window.as_str() {
            "" => Target::Foreground,
            wanted => self
                .known
                .target(&self.shared, wanted, now)
                .ok_or(Reason::Window(Hidden::TargetNotOpen))?,
        };
        let shown = self.panel.shown.is_some();
        let found = self
            .finder
            .find(self.desktop.as_mut(), &target, preview, shown)
            .map_err(Reason::Window)?;
        let front = self.desktop.foreground();
        for hwnd in [found.hwnd, front] {
            let pid = self.desktop.process(hwnd);
            if !self.games.contains(&pid) && self.desktop.is_game(hwnd) {
                self.games.push(pid);
            }
        }
        Ok(found)
    }

    fn follow_settings(&mut self) {
        let (settings, placement) = self.shared.store.placement();
        if placement != self.placement {
            // The position was reset in the settings; do not pin over it.
            self.placement = placement;
            self.dragged = None;
            if self.mover.is_dragging() {
                self.mover.drag_ended(self.desktop.clock());
                release_capture();
            }
        }
        let unlocked = self.shared.unlocked.load(Ordering::Acquire);
        if unlocked != self.mover.is_unlocked() {
            self.end_drag();
            self.mover.set_unlocked(unlocked);
            super::log(
                "INFO",
                if unlocked {
                    "已解锁位置，可以拖动"
                } else {
                    "已锁定位置"
                },
            );
        }
        if !Arc::ptr_eq(&settings, &self.settings) {
            self.settings = settings;
        }
        let cleared = self.timers.follow(&self.settings);
        self.handle_events(cleared);
    }

    /// Ends the timers of a window whose player left the game.
    fn notice_leaving(&mut self, now: u64) {
        // Others may have started a timer before this window was ever in front.
        for pid in self.timers.games() {
            if !self.games.contains(&pid) {
                self.games.push(pid);
            }
        }
        let wait = if self.timers.is_running() {
            CONNECTIONS_BUSY_MS
        } else {
            CONNECTIONS_IDLE_MS
        };
        let due = self
            .connections_at
            .is_none_or(|at| now.saturating_sub(at) >= wait);
        if !self.settings.clear_on_leave || self.games.is_empty() || !due {
            return;
        }
        self.connections_at = Some(now);
        let time = self.network.time();
        let open = self.network.connections(&self.games);
        for pid in self.games.clone() {
            let change = if self.network.is_running(pid) {
                let Some(open) = &open else {
                    continue;
                };
                let own: Vec<Connection> = open
                    .iter()
                    .filter(|(owner, _)| *owner == pid)
                    .map(|(_, connection)| *connection)
                    .collect();
                self.leaves.feed(pid, &own, time)
            } else {
                self.games.retain(|known| *known != pid);
                self.leaves.ended(pid);
                Change::Left(0)
            };
            // Ages tell from a log whether the guess was right.
            let next_began = match change {
                Change::Nothing => continue,
                Change::OtherEnded(age) => {
                    if self.timers.games().any(|game| game == pid) {
                        let age = age / 1_000;
                        super::log("INFO", &format!("其他连接结束（{age} 秒），保留倒数"));
                    }
                    continue;
                }
                Change::Left(age) => {
                    let age = age / 1_000;
                    super::log("INFO", &format!("有游戏窗口离开了游戏（连接 {age} 秒）"));
                    None
                }
                Change::NextGame(began) => {
                    super::log("INFO", "有游戏窗口进入了下一局");
                    Some(now as i64 - (time - began))
                }
            };
            let cleared = self.timers.leave(&self.settings, pid, next_began);
            self.handle_events(cleared);
        }
    }

    /// Paints the panel on a game window and answers the mouse there.
    fn appear(&mut self, found: &Found, now: u64) -> Result<(), Reason> {
        let settings = self.settings.clone();
        let pid = self.desktop.process(found.hwnd);
        let account = self.known.account(&self.shared, pid, now);
        let front = self.desktop.foreground();
        let edited = self.shared.preview.lock().clone();
        // The game itself always shows what it really uses.
        let edited = edited.filter(|_| !front.is_invalid() && !self.desktop.is_game(front));
        let profile = edited
            .and_then(|id| settings.profile(&id))
            .or_else(|| settings.profile_for(&account));
        let own = profile.map_or(&[][..], |profile| &profile.skills);
        let received = self.timers.received(&settings, &account, own);
        if profile.is_none() && received.is_empty() {
            return Err(Reason::NoProfile);
        }
        let profile_id = profile.map_or("", |profile| &profile.id);
        let shown_for = ShownFor {
            account: account.clone(),
            profile: profile_id.to_string(),
        };
        if self.shown_for.as_ref() != Some(&shown_for) {
            *self.shared.shown_for.lock() = Some(shown_for.clone());
            self.shown_for = Some(shown_for);
        }
        let mut look = settings.look.clone();
        look.show_name &= profile.is_some();
        if own.is_empty() && received.is_empty() && !look.show_name {
            return Err(Reason::NoSkills);
        }
        let received = received.into_iter().map(|skill| Icon { skill, own: None });
        let own = own.iter().map(|skill| Icon {
            skill: self.timers.cast_as(&settings, &account, own, skill),
            own: Some(skill),
        });
        // Next to the edge that moves, so that the account's own icons stay.
        let icons = if settings.place(&account, profile_id).right_edge {
            received.chain(own).collect()
        } else {
            own.chain(received).collect()
        };
        let content = Content {
            account: &account,
            profile: profile_id,
            icons,
        };

        let (keys, cursor) = (self.desktop.keys(), self.desktop.cursor());
        let panel = self.panel.shown.filter(|panel| {
            keys.ctrl && keys.alt && panel.contains(cursor) && self.movable.is_uppermost_at(cursor)
        });
        self.mover.look(keys, cursor, panel);

        let layout = Layout {
            look,
            per_row: profile.map_or(ProfileFields::default().per_row, |it| it.per_row),
            name: profile.map_or_else(String::new, |it| title(it, Language::current())),
            scale: look::scale(found.client.height, settings.follow_scale, found.dpi),
        };
        let drawn = self
            .draw(found, &settings, &content, &layout, now)
            .map_err(Reason::Window)?;
        match drawn {
            Ok(()) => self.paint_failed = false,
            Err(error) => {
                if !std::mem::replace(&mut self.paint_failed, true) {
                    super::log("ERROR", &format!("显示技能倒计时失败：{error}"));
                }
            }
        }
        Ok(())
    }

    fn draw(
        &mut self,
        found: &Found,
        settings: &Settings,
        content: &Content,
        layout: &Layout,
        now: u64,
    ) -> Result<Result<(), String>, Hidden> {
        let now = now as i64;
        let (account, profile) = (content.account, content.profile);
        let cells: Vec<Cell> = content
            .icons
            .iter()
            .map(|icon| cell(settings, &self.timers, account, icon, now))
            .collect();
        let flash = flash_is_on(now);
        let movable = self.mover.is_clickable();
        let repainted = match self.painter.panel(layout, &cells, flash, movable) {
            Ok(bitmap) => bitmap,
            Err(error) => return Ok(Err(error)),
        };
        let changed = repainted.is_some();
        if changed {
            self.painted = repainted;
        }
        let Some(bitmap) = self.painted.as_ref() else {
            return Ok(Ok(()));
        };
        let (width, height) = (bitmap.width, bitmap.height);
        if let Some((left, top)) = self.mover.dragged_to(width) {
            let panel = Rect {
                left,
                top,
                width,
                height,
            };
            self.dragged = Some(Place::at(&found.client, &panel, layout.scale));
        } else if settings.own_place(account, profile).is_none() {
            let place = settings.position.clone();
            self.shared
                .store
                .change_in_memory(|settings| settings.set_place(account, profile, place));
        }
        let place = self
            .dragged
            .as_ref()
            .unwrap_or_else(|| settings.place(account, profile))
            .on(&found.client, width, height, layout.scale);
        if self.finder.covered(self.desktop.as_mut(), found, &place) {
            return Err(Hidden::CoveredByGame);
        }
        if changed || self.panel.shown != Some(place) || !self.panel.undisturbed() {
            if let Err(error) = self.panel.show(place.left, place.top, bitmap) {
                return Ok(Err(error));
            }
            self.draws += 1;
        }
        self.panel.keep_above(found.hwnd, now as u64);
        self.panel.set_click_through(!movable);
        let shown = self
            .show_tip(found, place)
            .and_then(|()| self.show_center(found, settings, content, layout, now));
        Ok(shown)
    }

    fn show_tip(&mut self, found: &Found, place: Rect) -> Result<(), String> {
        let Some(tip) = self.mover.tip() else {
            self.tip.hide();
            self.tip_shown = None;
            return Ok(());
        };
        let wanted = (tip, Language::current(), place);
        if self.tip_shown == Some(wanted) && self.tip.undisturbed() {
            return Ok(());
        }
        let scale = look::scale(found.client.height, true, found.dpi);
        let text = tip.text(wanted.1);
        let bitmap = paint::tip(text, wanted.1, scale)?;
        let gap = ((10.0 * scale) as i32).max(4);
        let (left, top) = tip_origin(&found.client, &place, gap, bitmap.width, bitmap.height);
        self.tip.set_caption(text);
        self.tip.show(left, top, &bitmap)?;
        self.tip_shown = Some(wanted);
        Ok(())
    }

    /// The large countdown of the skill that ends first.
    fn show_center(
        &mut self,
        found: &Found,
        settings: &Settings,
        content: &Content,
        layout: &Layout,
        now: i64,
    ) -> Result<(), String> {
        let skills = content.icons.iter().map(|icon| icon.skill);
        let first = self.timers.center(settings, content.account, skills, now);
        let icon = first.and_then(|(skill, _)| {
            let mut icons = content.icons.iter();
            icons.find(|icon| icon.skill.id == skill.id)
        });
        let Some(icon) = icon else {
            self.center.hide();
            return Ok(());
        };
        let cell = cell(settings, &self.timers, content.account, icon, now);
        let repainted = self.painter.center(layout, &cell, flash_is_on(now))?;
        let changed = repainted.is_some();
        if changed {
            self.center_painted = repainted;
        }
        let Some(bitmap) = self.center_painted.as_ref() else {
            return Ok(());
        };
        let client = &found.client;
        let middle = look::round(f64::from(client.height) * look::CENTER_Y);
        let place = Rect {
            left: client.left + (client.width - bitmap.width) / 2,
            top: client.top + middle - bitmap.height / 2,
            width: bitmap.width,
            height: bitmap.height,
        };
        if self.finder.covered(self.desktop.as_mut(), found, &place) {
            self.center.hide();
            return Ok(());
        }
        if changed || self.center.shown != Some(place) || !self.center.undisturbed() {
            self.center.show(place.left, place.top, bitmap)?;
        }
        self.center.keep_above(found.hwnd, now as u64);
        Ok(())
    }

    fn disappear(&mut self, reason: Reason) {
        if self.mover.is_dragging() {
            self.end_drag();
        }
        if self.mover.hidden() {
            self.pinned("面板需要隐藏");
        }
        for layer in [&mut self.panel, &mut self.center, &mut self.tip] {
            layer.hide();
        }
        self.panel.set_click_through(true);
        self.tip_shown = None;
        self.place_changed = None;
        if self.logged != Some(Err(reason)) {
            let mut text = format!("隐藏面板：{}", reason.describe());
            if reason == Reason::Window(Hidden::ForegroundIsNotGame) {
                let foreground = self.desktop.foreground();
                text.push_str(&format!("（{}）", self.desktop.executable(foreground)));
            }
            super::log("INFO", &text);
            self.logged = Some(Err(reason));
        }
    }

    /// Keeps where a drag has left the panel.
    fn end_drag(&mut self) {
        if !self.mover.drag_ended(self.desktop.clock()) {
            return;
        }
        release_capture();
        let (Some(place), Some(shown)) = (self.dragged.take(), self.shown_for.clone()) else {
            return;
        };
        let kept = self.shared.store.pin(self.placement, |settings| {
            settings.set_place(&shown.account, &shown.profile, place);
        });
        if kept {
            self.settings = self.shared.store.settings();
        }
    }

    fn pinned(&mut self, why: &str) {
        super::log("INFO", &format!("已固定位置（{why}）"));
        if self.shared.unlocked.swap(false, Ordering::AcqRel) {
            self.shared.host.changed();
        }
    }

    fn log_shown(&mut self, now: u64) {
        let Some(place) = self.panel.shown else {
            return;
        };
        let on = (place, place.width);
        if self.logged == Some(Ok(on)) {
            self.place_changed = None;
            return;
        }
        // A window that is still being moved is logged where it ends up.
        if matches!(self.logged, Some(Ok(_))) {
            match self.place_changed {
                Some((seen, at)) if seen == on => {
                    if now.saturating_sub(at) < PLACE_SETTLED_MS {
                        return;
                    }
                }
                _ => {
                    self.place_changed = Some((on, now));
                    return;
                }
            }
        }
        self.place_changed = None;
        self.logged = Some(Ok(on));
        super::log("INFO", &format!("显示面板：{}", describe(&place)));
    }

    #[cfg(test)]
    pub(super) fn probe(&self) -> Probe {
        Probe {
            panel: self.panel.hwnd,
            center: self.center.hwnd,
            tip: self.tip.hwnd,
            shown: self.panel.shown,
            center_shown: self.center.shown,
            tip_shown: self.tip.shown,
            click_through: self.panel.is_click_through(),
            moving: self.mover.is_moving(),
            unlocked: self.mover.is_unlocked(),
            shown_for: self.shown_for.clone(),
            draws: self.draws,
            bitmap: self.painted.clone(),
        }
    }

    #[cfg(test)]
    pub(super) fn left(&self, account: &str, skill: &str) -> Option<i64> {
        let run = self.timers.get(&self.settings, account, skill)?;
        Some(run.left(self.desktop.clock() as i64))
    }
}

#[cfg(test)]
pub(super) struct Probe {
    pub panel: HWND,
    pub center: HWND,
    pub tip: HWND,
    pub shown: Option<Rect>,
    pub center_shown: Option<Rect>,
    pub tip_shown: Option<Rect>,
    pub click_through: bool,
    pub moving: bool,
    pub unlocked: bool,
    pub shown_for: Option<ShownFor>,
    pub draws: u64,
    pub bitmap: Option<Bitmap>,
}

/// Runs something with the panel of this thread.
#[cfg(test)]
pub(super) fn with_panel<T>(act: impl FnOnce(&mut PanelWindow) -> T) -> T {
    PANEL.with(|slot| act(slot.borrow_mut().as_mut().expect("the panel is open")))
}

/// The user's own name of a profile, and its class.
fn title(profile: &Profile, language: Language) -> String {
    let class = catalog::class_name(&profile.class, language);
    if class.is_empty() {
        profile.name.clone()
    } else {
        format!("{} ({class})", profile.name)
    }
}

fn cell(settings: &Settings, timers: &Timers, account: &str, icon: &Icon, now: i64) -> Cell {
    let skill = icon.skill;
    let run = timers.get(settings, account, &skill.id);
    let key = |of: fn(&Skill) -> &Shortcut| icon.own.map_or_else(String::new, |it| of(it).short());
    Cell {
        skill: skill.skill,
        first_key: key(|it| &it.key),
        second_key: key(|it| &it.key2),
        left: run.map(|run| run.left(now)),
        total: run.map_or(i64::from(skill.seconds) * 1_000, |run| run.total),
        warning: run.is_some_and(|run| run.is_warning(skill, now)),
    }
}

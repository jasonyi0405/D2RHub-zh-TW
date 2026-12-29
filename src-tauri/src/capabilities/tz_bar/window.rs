//! The bar's own thread: finds the game window, paints the bar on it and lets
//! the user move it. The mouse passes through and the game keeps the focus.

use super::alerts::{self, Alert, Alerts, Occasion};
use super::render::{Content, Entry, Look, Renderer};
use super::settings::{Layout, Position, ProgressPlace, TzBarSettings};
use super::sound::{Playing, Speech};
use super::style::Fit;
use super::zones::{Favorites, Picked, Zone};
use super::{Shared, LOG_MODULE};
use crate::capabilities::game_overlay::finder::{Desktop, Found, GameFinder, Hidden, Target};
use crate::capabilities::game_overlay::geometry::{tip_origin, Rect};
use crate::capabilities::game_overlay::mover::{Mover, Tip};
use crate::capabilities::game_overlay::paint::{self, Bitmap};
use crate::capabilities::game_overlay::window::{describe, release_capture, Layer, MovablePanel};
use crate::capabilities::game_overlay::Language;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetCapture;
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, LoadCursorW, PostQuitMessage,
    SetCursor, SetTimer, IDC_SIZEALL, MA_NOACTIVATE, MSG, WM_CAPTURECHANGED, WM_DPICHANGED,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WM_SETCURSOR, WM_TIMER,
};

const BAR_CLASS: PCWSTR = w!("D2RHubTzBar");
const TIP_CLASS: PCWSTR = w!("D2RHubTzBarTip");

const TICK_MS: u32 = 33;
const BLINK_MS: u64 = 10_000;
const BLINK_HALF_MS: u64 = 500;
/// The bar's place is logged again once it stayed elsewhere for this long.
const PLACE_SETTLED_MS: u64 = 1_000;

thread_local! {
    static BAR: RefCell<Option<BarWindow>> = const { RefCell::new(None) };
}

pub(super) fn run(
    shared: Arc<Shared>,
    desktop: Box<dyn Desktop>,
    stop: Arc<AtomicBool>,
) -> Result<(), String> {
    let hwnd = open(shared, desktop, super::unix_now, stop)?;
    super::log("INFO", "TZ 追踪条已启动");
    let result = if unsafe { SetTimer(hwnd, 1, TICK_MS, None) } == 0 {
        Err("无法创建计时器".to_string())
    } else {
        let mut message = MSG::default();
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
            unsafe { DispatchMessageW(&message) };
        }
        Ok(())
    };
    close();
    super::log("INFO", "TZ 追踪条已移除");
    result
}

/// Creates the windows on this thread. Messages reach them through `BAR`.
pub(super) fn open(
    shared: Arc<Shared>,
    desktop: Box<dyn Desktop>,
    wall_clock: fn() -> i64,
    stop: Arc<AtomicBool>,
) -> Result<HWND, String> {
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let mut renderer = Renderer::new()?;
    let (digits, cjk) = renderer.chosen_faces();
    super::log("INFO", &format!("使用的字体：数字 {digits}，中文 {cjk}"));
    let bar = Layer::create(BAR_CLASS, Some(window_proc), true)?;
    let tip = Layer::create(TIP_CLASS, Some(window_proc), true)?;
    let hwnd = bar.hwnd;
    BAR.set(Some(BarWindow::new(
        shared, desktop, wall_clock, stop, renderer, bar, tip,
    )));
    Ok(hwnd)
}

pub(super) fn close() {
    if let Some(window) = BAR.take() {
        for layer in [&window.tip, &window.bar] {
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
        BAR.with(|slot| {
            let mut slot = slot.try_borrow_mut().ok()?;
            let window = slot.as_mut()?;
            if window.bar.hwnd != hwnd {
                return None;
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

/// What decides whether anything has to be painted again.
#[derive(Clone, PartialEq)]
struct Moment {
    second: i64,
    feed: u64,
    settings: *const TzBarSettings,
    language: Language,
    movable: bool,
    blank: bool,
    client: Rect,
    dpi: u32,
}

struct Painted {
    look: Look,
    content: Content,
    fit: Fit,
    bitmap: Bitmap,
}

struct Blink {
    started_at: u64,
    current: bool,
    next: bool,
}

/// Favourites are matched every second, so they are prepared once per change.
struct Prepared {
    settings: Arc<TzBarSettings>,
    favorites: Favorites,
    font: Option<String>,
}

pub(super) struct BarWindow {
    shared: Arc<Shared>,
    desktop: Box<dyn Desktop>,
    wall_clock: fn() -> i64,
    stop: Arc<AtomicBool>,
    renderer: Renderer,
    bar: Layer,
    movable: MovablePanel,
    tip: Layer,
    finder: GameFinder,
    mover: Mover,
    /// Differs from the stored one only while the bar is dragged.
    position: Position,
    placement: u64,
    prepared: Option<Prepared>,
    moment: Option<Moment>,
    painted: Option<Painted>,
    tip_shown: Option<(Tip, Language, Rect)>,
    alerts: Alerts,
    alerts_second: i64,
    blink: Option<Blink>,
    playing: Option<Playing>,
    logged: Option<Result<(Rect, u32), Hidden>>,
    place_changed: Option<((Rect, u32), u64)>,
    paint_failed: bool,
}

impl BarWindow {
    fn new(
        shared: Arc<Shared>,
        desktop: Box<dyn Desktop>,
        wall_clock: fn() -> i64,
        stop: Arc<AtomicBool>,
        renderer: Renderer,
        bar: Layer,
        tip: Layer,
    ) -> Self {
        let (settings, placement) = shared.store.placement();
        Self {
            shared,
            desktop,
            wall_clock,
            stop,
            renderer,
            movable: MovablePanel::new(bar.hwnd),
            bar,
            tip,
            finder: GameFinder::default(),
            mover: Mover::default(),
            position: settings.position,
            placement,
            prepared: None,
            moment: None,
            painted: None,
            tip_shown: None,
            alerts: Alerts::default(),
            alerts_second: i64::MIN,
            blink: None,
            playing: None,
            logged: None,
            place_changed: None,
            paint_failed: false,
        }
    }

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
                if let Some(panel) = self.bar.shown {
                    let cursor = self.desktop.event_cursor();
                    if self
                        .mover
                        .left_down(now, cursor, &panel, self.position.anchor)
                    {
                        unsafe { SetCapture(self.bar.hwnd) };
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
        Some(LRESULT(0))
    }

    /// Brings the windows in line with the game, the settings and the data.
    pub(super) fn step(&mut self) {
        if self.stop.load(Ordering::Acquire) {
            self.end_drag();
            self.bar.hide();
            self.tip.hide();
            self.playing = None;
            unsafe { PostQuitMessage(0) };
            return;
        }
        let now = self.desktop.clock();
        self.follow_settings();
        self.remind(now);
        if self.mover.timed_out(now) {
            self.mover.pin();
            self.pinned("15 秒没有操作");
        }

        let preview = self.shared.preview.load(Ordering::Acquire) || self.mover.is_unlocked();
        let target = match self.settings().target_window.as_str() {
            "" => Target::Foreground,
            title => Target::Title(title.to_string()),
        };
        let shown = self.bar.shown.is_some();
        let result = self
            .finder
            .find(self.desktop.as_mut(), &target, preview, shown)
            .and_then(|found| self.appear(&found, now).map(|fit| (found, fit)));
        match result {
            Ok((found, fit)) => self.log_shown(&found, &fit, now),
            Err(hidden) => self.disappear(hidden),
        }
    }

    fn settings(&self) -> &TzBarSettings {
        // Prepared at the start of every step, before anything asks.
        &self
            .prepared
            .as_ref()
            .expect("settings are prepared")
            .settings
    }

    fn follow_settings(&mut self) {
        let (settings, placement) = self.shared.store.placement();
        if placement != self.placement {
            // The position was reset in the settings; do not pin over it.
            self.placement = placement;
            if self.mover.is_dragging() {
                self.mover.drag_ended(self.desktop.clock());
                release_capture();
            }
        }
        if !self.mover.is_dragging() {
            self.position = settings.position;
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

        let known = self
            .prepared
            .as_ref()
            .is_some_and(|prepared| Arc::ptr_eq(&prepared.settings, &settings));
        if !known {
            let family = settings.font_family.clone();
            let changed = self
                .prepared
                .as_ref()
                .is_none_or(|prepared| prepared.settings.font_family != family);
            let font = (!family.is_empty() && self.renderer.has_font(&family)).then_some(family);
            if changed && !settings.font_family.is_empty() {
                let found = if font.is_some() {
                    "已使用"
                } else {
                    "电脑上没有，改用系统默认："
                };
                super::log("INFO", &format!("字体{found} {}", settings.font_family));
            }
            self.prepared = Some(Prepared {
                favorites: Favorites::new(&settings.favorites),
                font,
                settings,
            });
        }
    }

    /// Paints the bar on a game window and answers the mouse there.
    fn appear(&mut self, found: &Found, now: u64) -> Result<Fit, Hidden> {
        let (keys, cursor) = (self.desktop.keys(), self.desktop.cursor());
        let panel = self.bar.shown.filter(|panel| {
            keys.ctrl && keys.alt && panel.contains(cursor) && self.movable.is_uppermost_at(cursor)
        });
        self.mover.look(keys, cursor, panel);
        let settings = self.settings();
        let fit = Fit::new(
            settings.font_size,
            settings.follow_window_size,
            found.client.height,
            found.dpi,
        );
        if let Err(error) = self.paint(found, &fit, now) {
            self.moment = None;
            self.painted = None;
            if !std::mem::replace(&mut self.paint_failed, true) {
                super::log("ERROR", &format!("绘制 TZ 追踪条失败：{error}"));
            }
            return Ok(fit);
        }
        let Some((width, height)) = self
            .painted
            .as_ref()
            .map(|painted| (painted.bitmap.width, painted.bitmap.height))
        else {
            return Ok(fit);
        };
        if let Some(corner) = self.mover.dragged_to(width) {
            self.position = Position::at(&found.client, corner, width, height, fit.scale);
        }
        let place = self.position.place(&found.client, width, height, fit.scale);
        if self.finder.covered(self.desktop.as_mut(), found, &place) {
            return Err(Hidden::CoveredByGame);
        }
        if let Err(error) = self.show(place, found) {
            if !std::mem::replace(&mut self.paint_failed, true) {
                super::log("ERROR", &format!("显示 TZ 追踪条失败：{error}"));
            }
            return Ok(fit);
        }
        self.bar.keep_above(found.hwnd, now);
        self.paint_failed = false;
        Ok(fit)
    }

    /// Renders the bar again when anything in it changed.
    fn paint(&mut self, found: &Found, fit: &Fit, now: u64) -> Result<(), String> {
        let second = (self.wall_clock)();
        let language = Language::current();
        let blank = self
            .blink
            .as_ref()
            .is_some_and(|blink| now.saturating_sub(blink.started_at) / BLINK_HALF_MS % 2 == 1);
        let (feed, revision) = {
            let feed = self.shared.feed.lock();
            (feed.0.clone(), feed.1)
        };
        let prepared = self.prepared.as_ref().expect("settings are prepared");
        let settings = &prepared.settings;
        let moment = Moment {
            second,
            feed: revision,
            settings: Arc::as_ptr(settings),
            language,
            movable: self.mover.is_clickable(),
            blank,
            client: found.client,
            dpi: found.dpi,
        };
        if self.moment.as_ref() == Some(&moment) {
            return Ok(());
        }
        let look = Look {
            order: settings.order,
            show_current: settings.show_current,
            vertical: settings.layout == Layout::Vertical,
            align: self.position.anchor,
            bold: settings.bold,
            font: prepared.font.clone(),
            time_color: settings.time_color.0,
            current_color: settings.current_color.0,
            next_color: settings.next_color.0,
            show_progress: settings.show_progress,
            progress_on_top: settings.progress_place == ProgressPlace::Top,
            background_opacity: settings.background_opacity,
            movable: moment.movable,
        };
        let mut content = content(&feed, second, &prepared.favorites, language);
        if let Some(blink) = self.blink.as_ref().filter(|_| blank) {
            content.current.blank = blink.current;
            content.next.blank = blink.next;
        }
        let same = self.painted.as_ref().is_some_and(|painted| {
            painted.look == look && painted.content == content && painted.fit == *fit
        });
        if !same {
            let bitmap = self.renderer.render(&look, &content, &fit.size)?;
            self.painted = Some(Painted {
                look,
                content,
                fit: *fit,
                bitmap,
            });
            // Makes the next comparison with the shown window fail.
            self.bar.shown = self.bar.shown.map(|shown| Rect { width: -1, ..shown });
        }
        self.moment = Some(moment);
        Ok(())
    }

    fn show(&mut self, place: Rect, found: &Found) -> Result<(), String> {
        let bitmap = &self.painted.as_ref().expect("painted before").bitmap;
        if self.bar.shown != Some(place) || !self.bar.undisturbed() {
            self.bar.show(place.left, place.top, bitmap)?;
        }
        self.bar.set_click_through(!self.mover.is_clickable());

        let Some(tip) = self.mover.tip() else {
            self.tip.hide();
            self.tip_shown = None;
            return Ok(());
        };
        let wanted = (tip, Language::current(), place);
        if self.tip_shown == Some(wanted) && self.tip.undisturbed() {
            return Ok(());
        }
        let scale = f64::from(found.client.height) / super::settings::UNITS_PER_HEIGHT;
        let text = tip.text(wanted.1);
        let bitmap = paint::tip(text, wanted.1, scale)?;
        let gap = ((10.0 * scale) as i32).max(4);
        let (left, top) = tip_origin(&found.client, &place, gap, bitmap.width, bitmap.height);
        self.tip.set_caption(text);
        self.tip.show(left, top, &bitmap)?;
        self.tip_shown = Some(wanted);
        Ok(())
    }

    fn disappear(&mut self, hidden: Hidden) {
        if self.mover.is_dragging() {
            self.end_drag();
        }
        if self.mover.hidden() {
            self.pinned("追踪条需要隐藏");
        }
        self.bar.hide();
        self.bar.set_click_through(true);
        self.tip.hide();
        self.tip_shown = None;
        self.moment = None;
        self.painted = None;
        self.place_changed = None;
        if self.logged != Some(Err(hidden)) {
            let mut text = format!("隐藏追踪条：{}", hidden.describe());
            if hidden == Hidden::ForegroundIsNotGame {
                let foreground = self.desktop.foreground();
                text.push_str(&format!("（{}）", self.desktop.executable(foreground)));
            }
            super::log("INFO", &text);
            self.logged = Some(Err(hidden));
        }
    }

    /// Saves where a drag has left the bar.
    fn end_drag(&mut self) {
        if !self.mover.drag_ended(self.desktop.clock()) {
            return;
        }
        release_capture();
        if let Err(error) = self.shared.store.pin(self.position, self.placement) {
            super::log("WARN", &error);
        }
    }

    fn pinned(&mut self, why: &str) {
        let position = self.position;
        super::log(
            "INFO",
            &format!(
                "已固定位置（{why}）：基准 {}，横向 {:.1}，离上缘 {:.1} 单位",
                position.anchor, position.offset_x, position.offset_y
            ),
        );
        if self.shared.unlocked.swap(false, Ordering::AcqRel) {
            self.shared.host.changed();
        }
    }

    fn remind(&mut self, now: u64) {
        if self
            .blink
            .as_ref()
            .is_some_and(|blink| now.saturating_sub(blink.started_at) >= BLINK_MS)
        {
            self.blink = None;
        }
        if self.playing.as_ref().is_some_and(Playing::is_over) {
            self.playing = None;
        }
        let second = (self.wall_clock)();
        if std::mem::replace(&mut self.alerts_second, second) == second {
            return;
        }
        let prepared = self.prepared.as_ref().expect("settings are prepared");
        let alert = {
            let feed = self.shared.feed.lock();
            let picked = feed.0.pick(second);
            // Observed even while reminders are off, so that switching them on
            // does not bring up what has long begun.
            self.alerts.observe(second, &picked, &prepared.favorites)
        };
        let Some(alert) = alert.filter(|_| prepared.settings.remind_favorites) else {
            return;
        };
        let language = Language::current();
        let speech = prepared.settings.speak_favorites.then(|| Speech {
            text: spoken(&alert, &prepared.favorites, language),
            language,
            volume: prepared.settings.voice_volume,
        });
        super::log("INFO", &described(&alert, speech.is_some()));
        self.blink = Some(Blink {
            started_at: now,
            current: alert.current,
            next: alert.next,
        });
        self.playing = None;
        self.playing = self.shared.host.play(speech);
    }

    fn log_shown(&mut self, found: &Found, fit: &Fit, now: u64) {
        let Some(place) = self.bar.shown else {
            return;
        };
        let on = (found.client, fit.size.setting);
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
        super::log(
            "INFO",
            &format!(
                "显示追踪条：{}；游戏客户区 {}，DPI {}，字体大小 {}",
                describe(&place),
                describe(&found.client),
                found.dpi,
                fit.size.setting,
            ),
        );
    }

    #[cfg(test)]
    pub(super) fn probe(&self) -> Probe {
        Probe {
            bar: self.bar.hwnd,
            tip: self.tip.hwnd,
            shown: self.bar.shown,
            tip_shown: self.tip.shown.is_some(),
            click_through: self.bar.is_click_through(),
            moving: self.mover.is_moving(),
            unlocked: self.mover.is_unlocked(),
            blinking: self.blink.is_some(),
            blank: self
                .painted
                .as_ref()
                .is_some_and(|it| it.content.current.blank || it.content.next.blank),
            texts: self.painted.as_ref().map(|it| {
                let content = &it.content;
                [&content.remaining, &content.current, &content.next]
                    .map(|entry| (entry.label.clone(), entry.value.clone()))
            }),
            bitmap: self.painted.as_ref().map(|it| it.bitmap.clone()),
        }
    }
}

#[cfg(test)]
pub(super) struct Probe {
    pub bar: HWND,
    pub tip: HWND,
    pub shown: Option<Rect>,
    pub tip_shown: bool,
    pub click_through: bool,
    pub moving: bool,
    pub unlocked: bool,
    pub blinking: bool,
    pub blank: bool,
    pub texts: Option<[(String, String); 3]>,
    pub bitmap: Option<Bitmap>,
}

/// Runs something with the bar of this thread.
#[cfg(test)]
pub(super) fn with_bar<T>(act: impl FnOnce(&mut BarWindow) -> T) -> T {
    BAR.with(|slot| act(slot.borrow_mut().as_mut().expect("the bar is open")))
}

/// The words on the bar for one moment.
pub(super) fn content(
    feed: &super::source::Feed,
    now: i64,
    favorites: &Favorites,
    language: Language,
) -> Content {
    let picked = feed.pick(now);
    let waiting = || language.choose(["等待中", "等待中", "Waiting"]).to_string();
    let name = |zone: Option<&Zone>| {
        if feed.is_synced() {
            zone.map_or_else(waiting, |zone| zone.title(favorites, language))
        } else {
            language
                .choose(["同步中...", "同步中...", "Syncing..."])
                .to_string()
        }
    };
    let entry = |label: [&str; 3], value: String| Entry {
        label: language.choose(label).to_string(),
        value,
        blank: false,
    };
    Content {
        remaining: entry(["剩餘時間", "剩余时间", "Time Left"], picked.time_left(now)),
        current: entry(
            ["目前", "当前", "Current"],
            match feed.notice(now) {
                Some(problem) => problem.text(language).to_string(),
                None => name(picked.current),
            },
        ),
        next: entry(["下一個", "下一个", "Next"], name(picked.next)),
        progress: Picked::progress(&picked, now),
    }
}

fn spoken(alert: &Alert, favorites: &Favorites, language: Language) -> String {
    let stop = language.choose(["。", "。", ". "]);
    alert
        .occasions
        .iter()
        .map(|(occasion, zone)| alerts::sentence(*occasion, zone, favorites, language))
        .collect::<Vec<_>>()
        .join(stop)
}

fn described(alert: &Alert, spoken: bool) -> String {
    let occasions: Vec<&str> = alert
        .occasions
        .iter()
        .map(|(occasion, _)| match occasion {
            Occasion::Started => "目前场景",
            Occasion::Queued => "排进下一个",
            Occasion::Soon => "五分钟后开始",
        })
        .collect();
    let voice = if spoken { "，语音" } else { "" };
    format!(
        "最爱场景提醒：{}（闪烁、提示音{voice}）",
        occasions.join("、")
    )
}

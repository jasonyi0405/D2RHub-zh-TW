//! The Terror Zone bar: one transparent line over the game with the time left,
//! the current and the next zone.
//!
//! It is part of D2RHub rather than an optional module. While it is switched
//! off there is no window, thread or timer.

mod alerts;
#[cfg(target_os = "windows")]
mod render;
mod settings;
#[cfg(target_os = "windows")]
mod sound;
mod source;
mod style;
#[cfg(target_os = "windows")]
mod text;
#[cfg(target_os = "windows")]
mod window;
mod zones;

#[cfg(test)]
mod alerts_tests;
#[cfg(all(test, target_os = "windows"))]
mod live_tests;
#[cfg(all(test, target_os = "windows"))]
mod render_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod source_tests;
#[cfg(all(test, target_os = "windows"))]
mod window_tests;
#[cfg(test)]
mod zones_tests;

pub(crate) use source::TestResult;
#[cfg(target_os = "windows")]
pub(crate) use text::FontChoice;
pub(crate) use zones::Place;

use super::game_overlay::finder::{game_window_titles, RealDesktop};
use super::game_overlay::Language;
use parking_lot::Mutex;
use serde_json::{Map, Value};
use settings::{Entry, Store, TzBarSettings};
use sound::{Playing, Speech};
use source::{Feed, FetchError, Fetcher, Internet, Origin, Server, Transport};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use zones::TokenProblem;

const LOG_MODULE: &str = "TzBar";

fn log(level: &str, message: &str) {
    crate::logger::log_msg(level, LOG_MODULE, message);
}

fn unix_now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// What the bar needs from D2RHub. Called on the bar's threads, so nothing
/// here may wait for them.
pub(crate) trait TzBarHost: Send + Sync {
    /// Something the settings page shows has changed.
    fn changed(&self);
    /// Plays a reminder. Tests count them instead.
    fn play(&self, speech: Option<Speech>) -> Option<Playing> {
        Playing::start(true, speech)
    }
}

struct Shared {
    store: Store,
    /// The data, and a number that changes with it.
    feed: Mutex<(Feed, u64)>,
    /// "Lock position" is off. Never stored: every start is locked.
    unlocked: AtomicBool,
    /// The settings page is open, so the bar also shows behind D2RHub.
    preview: AtomicBool,
    host: Box<dyn TzBarHost>,
}

impl Shared {
    fn publish(&self, feed: &Feed) {
        let mut shared = self.feed.lock();
        if shared.0 == *feed {
            return;
        }
        shared.0 = feed.clone();
        shared.1 += 1;
        drop(shared);
        self.host.changed();
    }
}

struct Workers {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Workers {
    fn start(shared: &Arc<Shared>) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let mut workers = Self {
            stop: stop.clone(),
            threads: Vec::new(),
        };
        let spawn = |name: &str, work: Box<dyn FnOnce() + Send>| {
            std::thread::Builder::new()
                .name(name.to_string())
                .spawn(work)
                .map_err(|error| format!("创建 TZ 追踪条线程失败：{error}"))
        };
        let (window_shared, window_stop) = (shared.clone(), stop.clone());
        workers.threads.push(spawn(
            "tz-bar",
            Box::new(move || {
                let desktop = Box::new(RealDesktop::new());
                if let Err(error) = window::run(window_shared, desktop, window_stop) {
                    log("ERROR", &format!("TZ 追踪条无法运行：{error}"));
                }
            }),
        )?);
        let fetch_shared = shared.clone();
        workers.threads.push(spawn(
            "tz-bar-data",
            Box::new(move || {
                let transport = Internet::new(stop.clone());
                keep_fetching(&fetch_shared, &transport, &stop);
            }),
        )?);
        Ok(workers)
    }

    fn are_running(&self) -> bool {
        self.threads.iter().all(|thread| !thread.is_finished())
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        for thread in self.threads.drain(..) {
            if thread.join().is_err() {
                log("ERROR", "TZ 追踪条线程异常退出");
            }
        }
    }
}

fn keep_fetching(shared: &Shared, transport: &dyn Transport, stop: &AtomicBool) {
    let mut fetcher = Fetcher::default();
    while !stop.load(Ordering::Acquire) {
        let settings = shared.store.settings();
        let (entry, revision) = shared.store.entry();
        let server = Server::choose(settings.source, Language::current());
        if fetcher.follow(server, revision) {
            shared.publish(fetcher.feed());
        }
        let now = unix_now();
        if fetcher.is_due(now) {
            fetcher.fetch(transport, &entry, now);
            shared.publish(fetcher.feed());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Everything the settings page shows, without the Token itself.
#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct TzBarState {
    pub settings: TzBarSettings,
    pub unlocked: bool,
    pub international: bool,
    pub has_token: bool,
    pub origin: Option<Origin>,
    pub updated_at: Option<i64>,
    pub token_problem: Option<TokenProblem>,
    pub error: Option<FetchError>,
}

/// The choices offered on the settings page.
#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct TzBarOptions {
    pub fonts: Vec<FontChoice>,
    pub windows: Vec<String>,
    pub places: Vec<Place>,
    pub voice_available: bool,
}

pub(crate) struct TzBar {
    shared: Arc<Shared>,
    /// D2RHub's runtime has been activated and is not shutting down.
    active: AtomicBool,
    workers: Mutex<Option<Workers>>,
    voice_test: Mutex<Option<Playing>>,
}

impl TzBar {
    pub(crate) fn open(app_data: &Path, host: Box<dyn TzBarHost>) -> Result<Self, String> {
        let store = Store::open(app_data).map_err(|error| error.to_string())?;
        Ok(Self {
            shared: Arc::new(Shared {
                store,
                feed: Mutex::default(),
                unlocked: AtomicBool::new(false),
                preview: AtomicBool::new(false),
                host,
            }),
            active: AtomicBool::new(false),
            workers: Mutex::new(None),
            voice_test: Mutex::new(None),
        })
    }

    pub(crate) fn activate(&self) {
        self.active.store(true, Ordering::Release);
        if let Err(error) = self.reconcile() {
            log("ERROR", &error);
        }
    }

    pub(crate) fn shut_down(&self) {
        self.active.store(false, Ordering::Release);
        if let Err(error) = self.reconcile() {
            log("ERROR", &error);
        }
        self.voice_test.lock().take();
    }

    /// Starts or ends the threads to match the latest intent. They never take
    /// the `workers` lock, so waiting for them here cannot deadlock.
    fn reconcile(&self) -> Result<(), String> {
        let mut workers = self.workers.lock();
        let wanted = self.active.load(Ordering::Acquire) && self.shared.store.settings().enabled;
        if !wanted {
            if workers.take().is_some() {
                self.shared.unlocked.store(false, Ordering::Release);
                self.shared.publish(&Feed::default());
            }
        } else if !workers.as_ref().is_some_and(Workers::are_running) {
            workers.take();
            *workers = Some(Workers::start(&self.shared)?);
        }
        Ok(())
    }

    pub(crate) fn state(&self) -> TzBarState {
        let settings = TzBarSettings::clone(&self.shared.store.settings());
        let feed = self.shared.feed.lock().0.clone();
        TzBarState {
            international: Server::choose(settings.source, Language::current())
                == Server::International,
            unlocked: self.shared.unlocked.load(Ordering::Acquire),
            has_token: self.shared.store.entry().0 != Entry::Empty,
            origin: feed.origin,
            updated_at: feed.updated_at,
            token_problem: feed.token_problem,
            error: feed.error,
            settings,
        }
    }

    pub(crate) fn change(&self, changes: Map<String, Value>) -> Result<TzBarState, String> {
        self.shared.store.change(changes)?;
        self.reconcile()?;
        self.shared.host.changed();
        Ok(self.state())
    }

    pub(crate) fn reset_position(&self) -> Result<TzBarState, String> {
        self.shared.store.reset_position()?;
        self.shared.host.changed();
        Ok(self.state())
    }

    pub(crate) fn set_unlocked(&self, unlocked: bool) -> TzBarState {
        let unlocked = unlocked && self.workers.lock().is_some();
        self.shared.unlocked.store(unlocked, Ordering::Release);
        self.state()
    }

    pub(crate) fn set_preview(&self, open: bool) {
        self.shared.preview.store(open, Ordering::Release);
    }

    pub(crate) fn token(&self) -> String {
        self.shared.store.token()
    }

    pub(crate) fn save_token(&self, text: &str) -> Result<TzBarState, String> {
        self.shared.store.save_token(text)?;
        Ok(self.state())
    }

    pub(crate) fn test_token(&self, text: &str) -> TestResult {
        let transport = Internet::new(Arc::new(AtomicBool::new(false)));
        source::test_entry(&transport, &Entry::parse(text), unix_now())
    }

    pub(crate) fn options(&self) -> TzBarOptions {
        let language = Language::current();
        let locale = language.choose(["zh-tw", "zh-cn", "en-us"]);
        TzBarOptions {
            fonts: text::installed_fonts(locale).unwrap_or_else(|error| {
                log("WARN", &format!("读取电脑上的字体失败：{error}"));
                Vec::new()
            }),
            windows: game_window_titles(),
            places: zones::favorite_choices(),
            voice_available: sound::has_voice(language),
        }
    }

    /// Lets the user hear the voice at a volume that need not be saved yet.
    pub(crate) fn test_voice(&self, volume: u32) -> Result<(), String> {
        let language = Language::current();
        if !sound::has_voice(language) {
            return Err("电脑上没有能用的语音".to_string());
        }
        let favorites = settings::TzBarSettings::default().favorites;
        let zone = zones::Zone {
            names: zones::ZoneNames::Codes(vec!["chaos_sanctuary".to_string()]),
            start: 0,
            end: 0,
        };
        let text = alerts::sentence(
            alerts::Occasion::Started,
            &zone,
            &zones::Favorites::new(&favorites),
            language,
        );
        let mut playing = self.voice_test.lock();
        playing.take();
        *playing = Playing::start(
            false,
            Some(Speech {
                text,
                language,
                volume,
            }),
        );
        Ok(())
    }
}

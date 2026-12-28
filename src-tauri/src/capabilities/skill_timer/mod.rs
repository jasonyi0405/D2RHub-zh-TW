//! Skill timers: icons over the game that count down after a skill's key was
//! pressed.
//!
//! It is part of D2RHub rather than an optional module. While it is switched
//! off there is no window, thread or input hook. The game's memory and
//! picture are never read, and keys are heard but never held back.

mod catalog;
mod keys;
mod leave;
#[cfg(target_os = "windows")]
mod letters;
mod look;
mod place;
#[cfg(target_os = "windows")]
mod render;
mod settings;
#[cfg(target_os = "windows")]
mod sound;
#[cfg(target_os = "windows")]
mod ticker;
mod timers;
#[cfg(target_os = "windows")]
mod window;

#[cfg(all(test, target_os = "windows"))]
mod live_tests;
#[cfg(all(test, target_os = "windows"))]
mod render_tests;
#[cfg(test)]
mod rules_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(all(test, target_os = "windows"))]
mod window_tests;

pub(crate) use sound::SoundProblem;

use super::game_overlay::finder::RealDesktop;
use parking_lot::Mutex;
use serde_json::{Map, Value};
use settings::Store;
use sound::{Player, Reminder};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use window::{RealNetwork, ShownFor};

const LOG_MODULE: &str = "SkillTimer";
/// In the settings, the window of the main account whichever that is.
const MAIN_ACCOUNT: &str = "main";

/// Never what was pressed, nor accounts, addresses or room names.
fn log(level: &str, message: &str) {
    crate::logger::log_msg(level, LOG_MODULE, message);
}

/// What the timers need from D2RHub. Called on the panel's thread, so nothing
/// here may wait for it.
pub(crate) trait SkillTimerHost: Send + Sync {
    /// Something the settings page shows has changed.
    fn changed(&self);
    /// The account a game process was started for.
    fn account_of(&self, pid: u32) -> Option<String>;
    fn process_of(&self, account: &str) -> Option<u32>;
    /// What D2RHub calls the game window of an account.
    fn title_of(&self, account: &str) -> Option<String>;
    fn main_account(&self) -> Option<String>;
    /// Plays a reminder. Tests count them instead.
    fn play(&self, player: &mut Player, skill: &str, reminder: Reminder) {
        player.play(skill, reminder);
    }
}

struct Shared {
    store: Store,
    /// "Lock position" is off. Never stored: every start is locked.
    unlocked: AtomicBool,
    /// The settings page is open on this profile, which may be none.
    preview: Mutex<Option<String>>,
    shown_for: Mutex<Option<ShownFor>>,
    host: Box<dyn SkillTimerHost>,
}

struct Worker {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn start(shared: Arc<Shared>) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let signal = stop.clone();
        let thread = std::thread::Builder::new()
            .name("skill-timer".to_string())
            .spawn(move || {
                let desktop = Box::new(RealDesktop::new());
                if let Err(error) = window::run(shared, desktop, Box::new(RealNetwork), signal) {
                    log("ERROR", &format!("技能倒计时无法运行：{error}"));
                }
            })
            .map_err(|error| format!("创建技能倒计时线程失败：{error}"))?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }

    fn is_running(&self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| !thread.is_finished())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if self
            .thread
            .take()
            .is_some_and(|thread| thread.join().is_err())
        {
            log("ERROR", "技能倒计时线程异常退出");
        }
    }
}

/// Everything the settings page shows.
#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct SkillTimerState {
    /// As in the settings file.
    pub settings: Value,
    pub unlocked: bool,
    /// Whether D2RHub knows which account is the main one.
    pub has_main_account: bool,
}

pub(crate) struct SkillTimer {
    shared: Arc<Shared>,
    /// D2RHub's runtime has been activated and is not shutting down.
    active: AtomicBool,
    worker: Mutex<Option<Worker>>,
    trial: Mutex<Player>,
}

impl SkillTimer {
    pub(crate) fn open(app_data: &Path, host: Box<dyn SkillTimerHost>) -> Self {
        Self {
            shared: Arc::new(Shared {
                store: Store::open(app_data),
                unlocked: AtomicBool::new(false),
                preview: Mutex::new(None),
                shown_for: Mutex::new(None),
                host,
            }),
            active: AtomicBool::new(false),
            worker: Mutex::new(None),
            trial: Mutex::default(),
        }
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
        *self.trial.lock() = Player::default();
    }

    /// Starts or ends the thread to match the latest intent. It never takes
    /// the `worker` lock, so waiting for it here cannot deadlock.
    fn reconcile(&self) -> Result<(), String> {
        let mut worker = self.worker.lock();
        let wanted = self.active.load(Ordering::Acquire) && self.shared.store.settings().enabled;
        if !wanted {
            if worker.take().is_some() {
                self.shared.unlocked.store(false, Ordering::Release);
                self.shared.shown_for.lock().take();
            }
        } else if !worker.as_ref().is_some_and(Worker::is_running) {
            worker.take();
            *worker = Some(Worker::start(self.shared.clone())?);
        }
        Ok(())
    }

    pub(crate) fn state(&self) -> SkillTimerState {
        SkillTimerState {
            settings: self.shared.store.settings().to_value(),
            unlocked: self.shared.unlocked.load(Ordering::Acquire),
            has_main_account: self.shared.host.main_account().is_some(),
        }
    }

    /// Whatever happened to the file, the change already holds.
    fn finish(&self) -> Result<SkillTimerState, String> {
        let saved = self.shared.store.save();
        self.reconcile()?;
        self.shared.host.changed();
        saved.map(|()| self.state())
    }

    pub(crate) fn change(&self, changes: &Map<String, Value>) -> Result<SkillTimerState, String> {
        self.shared.store.change(changes)?;
        self.finish()
    }

    /// Lets an account use a profile, or everybody else with an empty one.
    pub(crate) fn choose_profile(
        &self,
        account: &str,
        profile: &str,
    ) -> Result<SkillTimerState, String> {
        let settings = self.shared.store.settings();
        let index = settings
            .profiles
            .iter()
            .position(|known| known.id == profile)
            .ok_or("找不到这个配置，请重试")?;
        if !settings.can_use(index, account) {
            return Err("这个账号没有勾选这个配置".to_string());
        }
        self.shared
            .store
            .change_in_memory(|settings| settings.choose(account, index));
        self.finish()
    }

    /// Puts the panel back where it is without any settings. `profile` is the
    /// one being edited, should every profile have its own position.
    pub(crate) fn reset_position(&self, profile: &str) -> Result<SkillTimerState, String> {
        let account = self
            .shared
            .shown_for
            .lock()
            .as_ref()
            .map(|shown| shown.account.clone())
            .unwrap_or_default();
        self.shared.store.replace_place(|settings| {
            settings.set_place(&account, profile, place::Place::default());
        });
        self.finish()
    }

    pub(crate) fn set_unlocked(&self, unlocked: bool) -> SkillTimerState {
        let unlocked = unlocked && self.worker.lock().is_some();
        self.shared.unlocked.store(unlocked, Ordering::Release);
        self.state()
    }

    /// While the settings page is open the panel also shows behind D2RHub,
    /// with the profile that is being edited.
    pub(crate) fn set_preview(&self, profile: Option<String>) {
        *self.shared.preview.lock() = profile;
    }

    /// Lets the user hear a reminder that need not be saved yet.
    pub(crate) fn try_sound(
        &self,
        sound: u32,
        file: String,
        volume: u32,
    ) -> Result<(), SoundProblem> {
        if sound == settings::OWN_SOUND {
            if let Some(problem) = sound::check_file(&file) {
                return Err(problem);
            }
        }
        let reminder = Reminder {
            sound,
            file,
            volume,
        };
        self.trial.lock().play("trial", reminder);
        Ok(())
    }

    #[cfg(test)]
    fn is_running(&self) -> bool {
        self.worker.lock().is_some()
    }
}

/// Pictures of all skills as PNG files.
pub(crate) fn icons() -> impl Iterator<Item = (u32, &'static [u8])> {
    catalog::icons()
}

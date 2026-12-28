//! The on-screen button that starts a new room from the creator's game window.
//!
//! It only stands in for the "create room" hotkey: a confirmed press is put on
//! the hotkey's own queue, so checks, errors and the workflow stay shared.
//! While the preference is off or the module is stopped there is no window,
//! thread or timer.

mod model;
#[cfg(test)]
mod model_tests;
#[cfg(target_os = "windows")]
mod paint;
#[cfg(all(test, target_os = "windows"))]
mod paint_tests;
mod settings;
#[cfg(test)]
mod settings_tests;
#[cfg(target_os = "windows")]
mod window;

pub(crate) use settings::{FloatButtonSettings, FloatButtonSize};

use parking_lot::Mutex;
use settings::FloatButtonStore;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;

const LOG_MODULE: &str = "RoomFloatButton";

static LANGUAGE: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Language {
    Simplified,
    Traditional,
    English,
}

impl Language {
    fn current() -> Self {
        match LANGUAGE.load(Ordering::Relaxed) {
            1 => Self::Traditional,
            2 => Self::English,
            _ => Self::Simplified,
        }
    }
}

/// Bounded projection of the interface language. The button thread must not
/// wait for the configuration transaction, which may itself be stopping it.
pub(crate) fn project_language(app_language: &str) {
    let language = match app_language {
        "zh-TW" => 1,
        "en-US" | "en" => 2,
        _ => 0,
    };
    LANGUAGE.store(language, Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrimaryGame {
    NotConfigured,
    NotRunning,
    Running(u32),
}

/// What the button needs from the room-automation runtime. Implementations are
/// called on the button's thread and must not wait for lifecycle changes.
pub(crate) trait FloatButtonHost: Send + Sync {
    fn primary_game(&self) -> PrimaryGame;
    fn auto_followers(&self) -> bool;
    /// Whether the create hotkey would currently be refused by the workflow.
    fn workflow_running(&self) -> bool;
    /// Hands the press to the create hotkey's queue.
    fn press_create_hotkey(&self) -> Result<(), String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StopReason {
    SwitchedOff,
    ModuleStopped,
}

/// Owns the button's preferences and, only while it is needed, its thread.
pub(crate) struct FloatButton {
    store: Arc<FloatButtonStore>,
    host: Arc<dyn FloatButtonHost>,
    module_running: AtomicBool,
    #[cfg(target_os = "windows")]
    worker: Mutex<Option<window::Worker>>,
}

impl FloatButton {
    pub(crate) fn open(app_data: &Path, host: Arc<dyn FloatButtonHost>) -> Result<Self, String> {
        let store = FloatButtonStore::open(app_data).map_err(|error| error.to_string())?;
        Ok(Self {
            store: Arc::new(store),
            host,
            module_running: AtomicBool::new(false),
            #[cfg(target_os = "windows")]
            worker: Mutex::new(None),
        })
    }

    pub(crate) fn settings(&self) -> FloatButtonSettings {
        self.store.settings()
    }

    pub(crate) fn save(
        &self,
        enabled: bool,
        size: FloatButtonSize,
    ) -> Result<FloatButtonSettings, String> {
        let saved = self.store.save_preferences(enabled, size)?;
        self.reconcile()?;
        Ok(saved)
    }

    pub(crate) fn reset_position(&self) -> Result<FloatButtonSettings, String> {
        self.store.reset_position()
    }

    pub(crate) fn module_started(&self) {
        self.module_running.store(true, Ordering::Release);
        if let Err(error) = self.reconcile() {
            crate::logger::log_msg("ERROR", LOG_MODULE, &error);
        }
    }

    pub(crate) fn module_stopped(&self) {
        self.module_running.store(false, Ordering::Release);
        if let Err(error) = self.reconcile() {
            crate::logger::log_msg("ERROR", LOG_MODULE, &error);
        }
    }

    /// Starts or ends the button thread to match the latest intent. The thread
    /// never takes the `worker` lock, so waiting for it here cannot deadlock.
    #[cfg(target_os = "windows")]
    fn reconcile(&self) -> Result<(), String> {
        let mut worker = self.worker.lock();
        let reason = if !self.module_running.load(Ordering::Acquire) {
            Some(StopReason::ModuleStopped)
        } else if !self.store.settings().enabled {
            Some(StopReason::SwitchedOff)
        } else {
            None
        };
        match reason {
            Some(reason) => {
                if let Some(worker) = worker.take() {
                    worker.stop(reason);
                }
            }
            None if worker.as_ref().is_some_and(window::Worker::is_running) => {}
            None => {
                if let Some(ended) = worker.take() {
                    ended.stop(StopReason::ModuleStopped);
                }
                *worker = Some(window::Worker::start(
                    self.store.clone(),
                    self.host.clone(),
                )?);
            }
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    fn reconcile(&self) -> Result<(), String> {
        let _ = &self.host;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn is_active(&self) -> bool {
        self.worker.lock().is_some()
    }
}

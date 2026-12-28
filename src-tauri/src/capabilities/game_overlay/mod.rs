//! Pieces shared by the native windows D2RHub floats over the game: the room
//! button, the Terror Zone bar and the skill timers.
//!
//! Nothing here may activate a window: the game keeps the foreground through
//! every press and drag. All coordinates are physical pixels.

#[cfg(target_os = "windows")]
pub(crate) mod finder;
pub(crate) mod geometry;
pub(crate) mod mover;
#[cfg(target_os = "windows")]
pub(crate) mod paint;
pub(crate) mod sidecar;
#[cfg(target_os = "windows")]
pub(crate) mod text;
#[cfg(target_os = "windows")]
pub(crate) mod window;

#[cfg(all(test, target_os = "windows"))]
pub(crate) mod fake_desktop;
#[cfg(test)]
mod mover_tests;
#[cfg(all(test, target_os = "windows"))]
pub(crate) mod pictures;

use std::sync::atomic::{AtomicU8, Ordering};

static LANGUAGE: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Language {
    Simplified,
    Traditional,
    English,
}

impl Language {
    pub(crate) fn current() -> Self {
        match LANGUAGE.load(Ordering::Relaxed) {
            1 => Self::Traditional,
            2 => Self::English,
            _ => Self::Simplified,
        }
    }

    /// Picks from texts written as Traditional, Simplified, English.
    pub(crate) fn choose<T>(self, [traditional, simplified, english]: [T; 3]) -> T {
        match self {
            Self::Traditional => traditional,
            Self::Simplified => simplified,
            Self::English => english,
        }
    }
}

/// Bounded projection of the interface language. The window threads must not
/// wait for the configuration transaction, which may itself be stopping them.
pub(crate) fn project_language(app_language: &str) {
    let language = match app_language {
        "zh-TW" => 1,
        "en-US" | "en" => 2,
        _ => 0,
    };
    LANGUAGE.store(language, Ordering::Relaxed);
}

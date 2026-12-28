//! Preferences of the on-screen room button.
//!
//! They live in their own sidecar instead of the room-automation config:
//! committing that config cancels a running workflow and reloads the hotkeys,
//! which must never happen because a button was dragged or resized.

use crate::infrastructure::module_config::{ModuleConfigError, ModuleConfigStore};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;

const FLOAT_BUTTON_MODULE_ID: &str = "room-automation-float-button";
const SCHEMA_VERSION: u32 = 1;

/// One unit is the game's client height divided by this value.
pub(crate) const UNITS_PER_HEIGHT: f64 = 2160.0;
const DEFAULT_OFFSET: f64 = 40.0;
const MAX_OFFSET_X: f64 = 20_000.0;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FloatButtonSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl FloatButtonSize {
    pub(crate) fn units(self) -> f64 {
        match self {
            Self::Small => 90.0,
            Self::Medium => 120.0,
            Self::Large => 150.0,
        }
    }
}

/// Where the button is pinned, relative to the creator's game window. The
/// horizontal anchor is the third of the window holding the button (0, 0.5, 1),
/// so it stays beside the same game panel when the window changes shape.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct FloatButtonPosition {
    pub anchor: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

impl Default for FloatButtonPosition {
    fn default() -> Self {
        Self {
            anchor: 0.0,
            offset_x: DEFAULT_OFFSET,
            offset_y: DEFAULT_OFFSET,
        }
    }
}

impl FloatButtonPosition {
    fn from_payload(value: Option<&Value>) -> Option<Self> {
        let number = |key: &str| value?.get(key)?.as_f64().filter(|value| value.is_finite());
        let position = Self {
            anchor: number("anchor")?,
            offset_x: number("offset_x")?,
            offset_y: number("offset_y")?,
        };
        let sane = [0.0, 0.5, 1.0].contains(&position.anchor)
            && position.offset_x.abs() < MAX_OFFSET_X
            && (0.0..UNITS_PER_HEIGHT).contains(&position.offset_y);
        sane.then_some(position)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub(crate) struct FloatButtonSettings {
    pub enabled: bool,
    pub size: FloatButtonSize,
    pub position: FloatButtonPosition,
}

impl FloatButtonSettings {
    /// Reads each field on its own, so one missing or damaged value falls back
    /// to its default without discarding the others.
    fn from_payload(payload: &Value) -> Self {
        Self {
            enabled: payload
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or_default(),
            size: payload
                .get("size")
                .and_then(|size| serde_json::from_value(size.clone()).ok())
                .unwrap_or_default(),
            position: FloatButtonPosition::from_payload(payload.get("position"))
                .unwrap_or_default(),
        }
    }
}

struct Loaded {
    settings: FloatButtonSettings,
    /// Raw payload, so fields written by a newer version survive a save.
    payload: Map<String, Value>,
    generation: u64,
    /// Changes when the position is replaced from outside the button thread.
    placement_revision: u64,
}

pub(crate) struct FloatButtonStore {
    store: ModuleConfigStore,
    loaded: Mutex<Loaded>,
}

impl FloatButtonStore {
    pub(crate) fn open(app_data: &Path) -> Result<Self, ModuleConfigError> {
        let store = ModuleConfigStore::new(app_data, FLOAT_BUTTON_MODULE_ID, SCHEMA_VERSION)?;
        let (payload, generation) = match store.load::<Value>() {
            Ok(Some(envelope)) => (envelope.payload, envelope.generation),
            Ok(None) => (Value::Null, 0),
            Err(error) => {
                warn(&format!("浮动按钮设置读取失败，改用默认值：{error}"));
                set_aside_damaged(&store, &error);
                (Value::Null, 0)
            }
        };
        let settings = FloatButtonSettings::from_payload(&payload);
        let payload = match payload {
            Value::Object(payload) => payload,
            _ => Map::new(),
        };
        Ok(Self {
            store,
            loaded: Mutex::new(Loaded {
                settings,
                payload,
                generation,
                placement_revision: 0,
            }),
        })
    }

    pub(crate) fn settings(&self) -> FloatButtonSettings {
        self.loaded.lock().settings
    }

    pub(crate) fn placement(&self) -> (FloatButtonSettings, u64) {
        let loaded = self.loaded.lock();
        (loaded.settings, loaded.placement_revision)
    }

    pub(crate) fn save_preferences(
        &self,
        enabled: bool,
        size: FloatButtonSize,
    ) -> Result<FloatButtonSettings, String> {
        let mut loaded = self.loaded.lock();
        let next = FloatButtonSettings {
            enabled,
            size,
            ..loaded.settings
        };
        self.commit(&mut loaded, next)?;
        Ok(next)
    }

    pub(crate) fn reset_position(&self) -> Result<FloatButtonSettings, String> {
        let mut loaded = self.loaded.lock();
        let next = FloatButtonSettings {
            position: FloatButtonPosition::default(),
            ..loaded.settings
        };
        self.commit(&mut loaded, next)?;
        loaded.placement_revision += 1;
        Ok(next)
    }

    /// Records where the user pinned the button. A failed write still keeps the
    /// new place for this run; `revision` drops a pin that raced with a reset.
    pub(crate) fn pin(&self, position: FloatButtonPosition, revision: u64) -> Result<(), String> {
        let mut loaded = self.loaded.lock();
        if loaded.placement_revision != revision || loaded.settings.position == position {
            return Ok(());
        }
        let next = FloatButtonSettings {
            position,
            ..loaded.settings
        };
        let saved = self.commit(&mut loaded, next);
        loaded.settings = next;
        saved
    }

    fn commit(&self, loaded: &mut Loaded, next: FloatButtonSettings) -> Result<(), String> {
        let mut payload = loaded.payload.clone();
        if let Value::Object(fields) =
            serde_json::to_value(next).map_err(|error| error.to_string())?
        {
            payload.extend(fields);
        }
        let saved = self
            .store
            .save_if_generation(loaded.generation, Value::Object(payload.clone()))
            .map_err(|error| format!("保存浮动按钮设置失败：{error}"))?;
        loaded.generation = saved.generation;
        loaded.payload = payload;
        loaded.settings = next;
        Ok(())
    }
}

/// A sidecar that cannot be parsed and has no backup would block every later
/// save. Keep it under another name so defaults can be stored again.
fn set_aside_damaged(store: &ModuleConfigStore, error: &ModuleConfigError) {
    if !matches!(
        error,
        ModuleConfigError::CorruptArtifact { .. } | ModuleConfigError::UnsafeRecovery { .. }
    ) {
        return;
    }
    let tag = uuid::Uuid::new_v4().simple().to_string();
    for (path, label) in [
        (store.config_path(), "config"),
        (store.backup_path(), "backup"),
        (store.staging_path(), "staging"),
    ] {
        if !path.is_file() {
            continue;
        }
        let kept = store
            .module_dir()
            .join(format!("{label}.damaged-{tag}.json"));
        if let Err(error) = std::fs::rename(&path, &kept) {
            warn(&format!("无法移开损坏的浮动按钮设置文件：{error}"));
        }
    }
}

fn warn(message: &str) {
    crate::logger::log_msg("WARN", super::LOG_MODULE, message);
}

//! A module's own settings file, which outlives fields it does not know and
//! never blocks later saves when it was damaged.

use crate::infrastructure::module_config::{ModuleConfigError, ModuleConfigStore};
use serde_json::{Map, Value};
use std::path::Path;

pub(crate) struct Sidecar {
    store: ModuleConfigStore,
    payload: Map<String, Value>,
    generation: u64,
}

impl Sidecar {
    /// `warn` receives what went wrong while reading; the settings then start
    /// empty and the damaged file is kept under another name.
    pub(crate) fn open(
        app_data: &Path,
        module_id: &str,
        schema: u32,
        warn: impl Fn(&str),
    ) -> Result<Self, ModuleConfigError> {
        let store = ModuleConfigStore::new(app_data, module_id, schema)?;
        let (payload, generation) = match store.load::<Value>() {
            Ok(Some(envelope)) => (envelope.payload, envelope.generation),
            Ok(None) => (Value::Null, 0),
            Err(error) => {
                warn(&format!("设置读取失败，改用默认值：{error}"));
                set_aside_damaged(&store, &error, &warn);
                (Value::Null, 0)
            }
        };
        let payload = match payload {
            Value::Object(payload) => payload,
            _ => Map::new(),
        };
        Ok(Self {
            store,
            payload,
            generation,
        })
    }

    pub(crate) fn payload(&self) -> &Map<String, Value> {
        &self.payload
    }

    /// Replaces the given fields and keeps every other one, so what a newer
    /// version wrote survives.
    pub(crate) fn save(&mut self, fields: Map<String, Value>) -> Result<(), ModuleConfigError> {
        let mut payload = self.payload.clone();
        payload.extend(fields);
        let saved = self
            .store
            .save_if_generation(self.generation, Value::Object(payload.clone()))?;
        self.generation = saved.generation;
        self.payload = payload;
        Ok(())
    }
}

/// A sidecar that cannot be parsed and has no backup would block every later
/// save. Keep it under another name so defaults can be stored again.
fn set_aside_damaged(store: &ModuleConfigStore, error: &ModuleConfigError, warn: impl Fn(&str)) {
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
            warn(&format!("无法移开损坏的设置文件：{error}"));
        }
    }
}

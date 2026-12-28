use super::settings::*;
use serde_json::{json, Value};
use std::path::PathBuf;

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "d2rhub_float_button_settings_{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn sidecar(&self) -> PathBuf {
        self.0
            .join("modules")
            .join("room-automation-float-button")
            .join("config.json")
    }

    fn write_payload(&self, payload: Value) {
        std::fs::create_dir_all(self.sidecar().parent().unwrap()).unwrap();
        let envelope = json!({
            "format_version": 1,
            "module_id": "room-automation-float-button",
            "schema_version": 1,
            "generation": 7,
            "payload": payload,
        });
        std::fs::write(self.sidecar(), envelope.to_string()).unwrap();
    }

    fn open(&self) -> FloatButtonStore {
        FloatButtonStore::open(&self.0).unwrap()
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pinned() -> FloatButtonPosition {
    FloatButtonPosition {
        anchor: 0.5,
        offset_x: -12.5,
        offset_y: 300.0,
    }
}

#[test]
fn an_installation_without_the_file_starts_disabled_and_writes_nothing() {
    let root = TestDirectory::new();
    let settings = root.open().settings();
    assert!(!settings.enabled);
    assert_eq!(settings.size, FloatButtonSize::Medium);
    assert_eq!(settings.position, FloatButtonPosition::default());
    assert!(!root.0.join("modules").exists());
}

#[test]
fn preferences_and_pin_survive_a_restart() {
    let root = TestDirectory::new();
    let store = root.open();
    store
        .save_preferences(true, FloatButtonSize::Large)
        .unwrap();
    let (_, revision) = store.placement();
    store.pin(pinned(), revision).unwrap();

    let reopened = root.open();
    let settings = reopened.settings();
    assert!(settings.enabled);
    assert_eq!(settings.size, FloatButtonSize::Large);
    assert_eq!(settings.position, pinned());

    let reset = reopened.reset_position().unwrap();
    assert_eq!(reset.position, FloatButtonPosition::default());
    assert!(reset.enabled);
    assert_eq!(root.open().settings(), reset);
}

#[test]
fn a_pin_that_raced_with_a_reset_is_dropped() {
    let root = TestDirectory::new();
    let store = root.open();
    let (_, stale) = store.placement();
    store.reset_position().unwrap();
    store.pin(pinned(), stale).unwrap();
    assert_eq!(store.settings().position, FloatButtonPosition::default());
}

#[test]
fn unreasonable_values_fall_back_one_by_one_and_unknown_fields_stay() {
    for position in [
        json!(null),
        json!({"anchor": 0.0, "offset_x": 40.0}),
        json!({"anchor": 0.25, "offset_x": 40.0, "offset_y": 40.0}),
        json!({"anchor": 1.0, "offset_x": 20_000.0, "offset_y": 40.0}),
        json!({"anchor": 1.0, "offset_x": 0.0, "offset_y": -1.0}),
        json!({"anchor": 1.0, "offset_x": 0.0, "offset_y": 2160.0}),
        json!({"anchor": "left", "offset_x": 0.0, "offset_y": 0.0}),
    ] {
        let root = TestDirectory::new();
        root.write_payload(json!({
            "enabled": true, "size": "huge", "position": position, "from_the_future": 3,
        }));
        let store = root.open();
        let settings = store.settings();
        assert!(settings.enabled);
        assert_eq!(settings.size, FloatButtonSize::Medium);
        assert_eq!(settings.position, FloatButtonPosition::default());

        store
            .save_preferences(true, FloatButtonSize::Small)
            .unwrap();
        let saved: Value = serde_json::from_slice(&std::fs::read(root.sidecar()).unwrap()).unwrap();
        assert_eq!(saved["payload"]["from_the_future"], 3);
        assert_eq!(saved["payload"]["size"], "small");
        assert_eq!(saved["generation"], 8);
    }
}

#[test]
fn a_damaged_file_is_kept_aside_and_saving_works_again() {
    let root = TestDirectory::new();
    std::fs::create_dir_all(root.sidecar().parent().unwrap()).unwrap();
    std::fs::write(root.sidecar(), "{ not json").unwrap();
    let store = root.open();
    assert_eq!(store.settings(), FloatButtonSettings::default());
    store
        .save_preferences(true, FloatButtonSize::Small)
        .unwrap();
    assert!(root.open().settings().enabled);
    let kept = std::fs::read_dir(root.sidecar().parent().unwrap())
        .unwrap()
        .flatten()
        .find(|entry| entry.file_name().to_string_lossy().contains("damaged"))
        .unwrap();
    assert_eq!(std::fs::read_to_string(kept.path()).unwrap(), "{ not json");
}

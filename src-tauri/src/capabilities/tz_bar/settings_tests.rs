use super::settings::*;
use crate::capabilities::game_overlay::geometry::Rect;
use serde_json::{json, Map, Value};
use std::path::PathBuf;

pub(super) struct TestDirectory(pub PathBuf);

impl TestDirectory {
    pub(super) fn new() -> Self {
        let name = format!("d2rhub_tz_bar_{}", uuid::Uuid::new_v4().simple());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("modules").join("tz-bar").join("config.json")
    }

    fn write_payload(&self, payload: Value) {
        std::fs::create_dir_all(self.file().parent().unwrap()).unwrap();
        let envelope = json!({
            "format_version": 1,
            "module_id": "tz-bar",
            "schema_version": 1,
            "generation": 7,
            "payload": payload,
        });
        std::fs::write(self.file(), envelope.to_string()).unwrap();
    }

    pub(super) fn open(&self) -> Store {
        Store::open(&self.0).unwrap()
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn changes(value: Value) -> Map<String, Value> {
    let Value::Object(changes) = value else {
        panic!("not an object");
    };
    changes
}

#[test]
fn a_new_installation_has_the_documented_defaults() {
    let root = TestDirectory::new();
    let settings = root.open().settings();
    assert!(!root.file().exists());
    let value = serde_json::to_value(&*settings).unwrap();
    let mut expected = json!({
        "enabled": true,
        "show_current": true,
        "layout": "horizontal",
        "order": "rcn",
        "font_size": 32,
        "follow_window_size": true,
        "bold": true,
        "current_color": "#AF64FD",
        "next_color": "#FF9900",
        "time_color": "#90EE90",
        "show_progress": true,
        "progress_place": "bottom",
        "font_family": "",
        "background_opacity": 0,
        "target_window": "",
        "position": { "anchor": 1.0, "offset_x": 311.5, "offset_y": 6.4 },
        "remind_favorites": true,
        "speak_favorites": false,
        "voice_volume": 70,
        "source": "auto",
    });
    expected["favorites"] = value["favorites"].clone();
    assert_eq!(value, expected);
    assert_eq!(value["favorites"].as_array().unwrap().len(), 20);
}

#[test]
fn every_setting_is_saved_and_survives_a_restart() {
    let root = TestDirectory::new();
    let wanted = json!({
        "enabled": false,
        "show_current": false,
        "layout": "vertical",
        "order": "ncr",
        "font_size": 24,
        "follow_window_size": false,
        "bold": false,
        "current_color": "#010203",
        "next_color": "#0A0B0C",
        "time_color": "#FFFFFF",
        "show_progress": false,
        "progress_place": "top",
        "font_family": "Segoe UI",
        "background_opacity": 52,
        "target_window": "主號",
        "favorites": ["pit", "tristram"],
        "remind_favorites": false,
        "speak_favorites": true,
        "voice_volume": 5,
        "source": "international",
    });
    let store = root.open();
    for (name, value) in wanted.as_object().unwrap() {
        store
            .change(Map::from_iter([(name.clone(), value.clone())]))
            .unwrap();
    }
    for settings in [store.settings(), root.open().settings()] {
        let mut value = serde_json::to_value(&*settings).unwrap();
        value.as_object_mut().unwrap().remove("position");
        assert_eq!(value, wanted);
    }
}

#[test]
fn a_bad_or_missing_field_only_loses_itself() {
    let root = TestDirectory::new();
    root.write_payload(json!({
        "enabled": "yes",
        "order": "rrr",
        "font_size": 33,
        "background_opacity": 101,
        "current_color": "red",
        "position": { "anchor": 0.3, "offset_x": 1.0, "offset_y": 1.0 },
        "favorites": ["The_Pit_Level_1", "nowhere", "Chaos_Sanctuary"],
        "voice_volume": 30,
        "from_a_later_version": { "kept": true },
    }));
    let store = root.open();
    let settings = store.settings();
    let defaults = TzBarSettings::default();
    assert_eq!(settings.voice_volume, 30);
    assert_eq!(settings.favorites, ["pit", "chaos_sanctuary"]);
    assert!(settings.enabled);
    assert_eq!(settings.order, defaults.order);
    assert_eq!(settings.font_size, 32);
    assert_eq!(settings.background_opacity, 0);
    assert_eq!(settings.current_color, defaults.current_color);
    assert_eq!(settings.position, defaults.position);

    store.change(changes(json!({ "bold": false }))).unwrap();
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(root.file()).unwrap()).unwrap();
    assert_eq!(
        written["payload"]["from_a_later_version"]["kept"],
        json!(true)
    );
}

#[test]
fn an_invalid_change_changes_nothing() {
    let root = TestDirectory::new();
    let store = root.open();
    for bad in [
        json!({ "bold": false, "font_size": 13 }),
        json!({ "bold": false, "layout": "diagonal" }),
        json!({ "bold": false, "voice_volume": 200 }),
    ] {
        assert!(store.change(changes(bad)).is_err());
        assert_eq!(*store.settings(), TzBarSettings::default());
    }
}

#[test]
fn the_token_is_encrypted_and_never_printed() {
    const TOKEN: &str = "made-up-test-token-0815";
    let root = TestDirectory::new();
    let store = root.open();
    store.save_token(&format!("  {TOKEN}  ")).unwrap();
    store.change(changes(json!({ "bold": false }))).unwrap();
    let written = std::fs::read_to_string(root.file()).unwrap();
    assert!(!written.contains(TOKEN));

    let reopened = root.open();
    assert_eq!(reopened.token(), TOKEN);
    let (entry, _) = reopened.entry();
    assert_eq!(entry, Entry::Token(TOKEN.to_string()));
    assert!(!format!("{entry:?}").contains(TOKEN));
    let shown = serde_json::to_string(&*reopened.settings()).unwrap();
    assert!(!shown.contains(TOKEN) && !shown.contains("token"));

    reopened.save_token("").unwrap();
    assert_eq!(root.open().entry().0, Entry::Empty);
}

#[test]
fn the_token_field_also_takes_an_address() {
    assert_eq!(Entry::parse("  "), Entry::Empty);
    assert_eq!(
        Entry::parse(" https://example.test/tz "),
        Entry::Url("https://example.test/tz".to_string())
    );
    assert_eq!(
        Entry::parse("HTTPS://example.test/tz"),
        Entry::Url("HTTPS://example.test/tz".to_string())
    );
    assert_eq!(Entry::parse("abc"), Entry::Token("abc".to_string()));
}

fn window(width: i32, height: i32) -> Rect {
    Rect {
        left: 100,
        top: 50,
        width,
        height,
    }
}

#[test]
fn the_default_place_is_the_measured_one_and_grows_to_the_left() {
    let client = window(3840, 2018);
    let scale = 2018.0 / UNITS_PER_HEIGHT;
    let position = Position::default();
    for width in [962, 1100] {
        let place = position.place(&client, width, 76, scale);
        assert_eq!(client.right() - place.right(), 291);
        assert_eq!(place.top - client.top, 6);
    }
}

#[test]
fn a_place_is_remembered_by_the_third_it_lies_in() {
    let client = window(3000, 1500);
    let scale = 1500.0 / UNITS_PER_HEIGHT;
    for (left, anchor) in [(20, 0.0), (1100, 0.5), (2300, 1.0)] {
        let position = Position::at(&client, (client.left + left, 250), 600, 70, scale);
        assert_eq!(position.anchor, anchor);
        let place = position.place(&client, 600, 70, scale);
        assert_eq!((place.left, place.top), (client.left + left, 250));

        let wider = position.place(&client, 700, 70, scale);
        match anchor {
            0.0 => assert_eq!(wider.left, place.left),
            1.0 => assert_eq!(wider.right(), place.right()),
            _ => assert_eq!(wider.left + 350, place.left + 300),
        }
        // The same relative place on a window of half the size.
        let small = window(1500, 750);
        let half = position.place(&small, 300, 35, scale / 2.0);
        assert!((half.left - small.left - left / 2).abs() <= 1);
        assert!((half.top - small.top - (250 - client.top) / 2).abs() <= 1);
    }
}

#[test]
fn the_bar_never_leaves_the_window() {
    let client = window(1920, 1080);
    let scale = 0.5;
    for corner in [(-5000, -5000), (9000, 9000), (-5000, 9000)] {
        let position = Position::at(&client, corner, 700, 60, scale);
        let place = position.place(&client, 700, 60, scale);
        assert!(place.left >= client.left && place.right() <= client.right());
        assert!(place.top >= client.top && place.bottom() <= client.bottom());
    }
    // Wider than the window: the beginning stays readable.
    let place = Position::default().place(&window(600, 400), 700, 60, scale);
    assert_eq!((place.left, place.top), (100, 53));
}

#[test]
fn pinning_keeps_the_place_and_a_reset_wins_over_a_late_pin() {
    let root = TestDirectory::new();
    let store = root.open();
    let (_, revision) = store.placement();
    let place = Position {
        anchor: 0.0,
        offset_x: 12.0,
        offset_y: 34.0,
    };
    store.pin(place, revision).unwrap();
    assert_eq!(root.open().settings().position, place);
    store.reset_position().unwrap();
    store.pin(place, revision).unwrap();
    assert_eq!(store.settings().position, Position::default());
    // A settings change never carries a position with it.
    store
        .change(changes(json!({ "position": place, "bold": false })))
        .unwrap();
    assert_eq!(store.settings().position, Position::default());
}

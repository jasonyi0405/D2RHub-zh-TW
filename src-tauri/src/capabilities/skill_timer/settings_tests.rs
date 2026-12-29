use super::keys::{Press, Shortcut};
use super::place::Base;
use super::settings::{Corner, Effect, PositionBy, Settings, Store};
use serde_json::{json, Map, Value};
use std::path::PathBuf;

fn folder(name: &str) -> (PathBuf, PathBuf) {
    let app_data = std::env::temp_dir().join(format!(
        "d2rhub-skill-timer-{name}-{}",
        uuid::Uuid::new_v4().simple()
    ));
    let folder = app_data.join("modules").join("skill-timer");
    std::fs::create_dir_all(&folder).unwrap();
    (app_data, folder.join("config.json"))
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        _ => unreachable!("an object"),
    }
}

/// The shape of the example that came with the specification.
fn example() -> Value {
    serde_json::from_str(
        r#"{
        "version": 1, "enabled": true, "active": 1,
        "next_key": "PageDown", "prev_key": "PageUp",
        "clear_key": "", "clear_ignore": ["I", "Ctrl+C"],
        "clear_on_leave": true, "loose_modifiers": false,
        "follow_scale": true, "per_account": true,
        "account_profiles": {"acc-2": "p1"},
        "position_by": "shared", "target_window": "main",
        "look": {
            "icon": 80, "effect": "radial", "show_timer": true, "timer_font": 24,
            "timer_pos": "br", "minutes": false, "show_key": true, "key_font": 24,
            "key_pos": "tl", "show_name": false, "background": 0
        },
        "position": {"h": "right", "base": "center", "v": "bottom", "x": 225.0, "y": 375.0},
        "account_positions": {},
        "profiles": [
            {"id": "p1", "name": "法師", "class": "sor", "per_row": 10, "accounts": [],
             "position": null, "skills": [
                {"id": "s1", "skill": 155, "key": "F9", "key2": "", "window": "", "also": [], "group": 0,
                 "seconds": 220, "warn": 10, "sound": 0, "sound_file": "", "volume": 20,
                 "center": false},
                {"id": "s2", "skill": 40, "key": "Middle", "key2": "WheelUp", "window": "main",
                 "also": ["main", "acc-2"], "group": 1, "seconds": 276, "warn": 10, "sound": 99,
                 "sound_file": "C:\\a.wav", "volume": 50, "center": true}
             ]},
            {"id": "p2", "name": "刺客", "class": "ass", "per_row": 4,
             "accounts": ["acc-2"], "position": null, "skills": []}
        ]
    }"#,
    )
    .unwrap()
}

#[test]
fn a_file_is_read_and_written_in_the_same_shape() {
    let settings = Settings::from_value(&example());
    assert!(settings.enabled && settings.look.show_key);
    assert_eq!(settings.active, 1);
    assert_eq!(settings.profiles[0].skills[1].seconds, 276);
    assert_eq!(settings.profiles[0].skills[1].sound, 99);
    assert_eq!(settings.account_profiles["acc-2"], "p1");
    assert_eq!(settings.to_value(), example());
}

#[test]
fn what_is_missing_wrong_or_unknown_does_no_harm() {
    assert_eq!(Settings::from_value(&json!({})), Settings::default());
    let settings = Settings::from_value(&json!({
        "future": {"a": 1}, "enabled": "yes", "active": 9, "next_key": 5,
        "clear_key": "SomethingNew", "position_by": "moon",
        "look": {"icon": 85, "effect": "spiral", "timer_font": 99, "shine": 3},
        "position": {"h": "left", "v": "top", "x": 10, "y": "far", "z": 2},
        "profiles": [
            {"name": "x", "color": "red", "skills": [
                {"skill": 270, "seconds": 0, "note": "mine"},
                {"skill": 270}, "nonsense", {"skill": 9_999},
            ]},
            7,
        ],
    }));
    let default = Settings::default();
    assert_eq!(settings.enabled, default.enabled);
    assert_eq!(settings.active, 0, "there is only one profile");
    assert_eq!(settings.next_key, default.next_key);
    assert_eq!(settings.position_by, PositionBy::Shared);
    assert_eq!(settings.look.icon, 80);
    assert_eq!(settings.look.effect, Effect::Radial);
    assert_eq!(settings.look.timer_font, 24);
    assert_eq!(settings.position.base, Base::Left);
    assert_eq!((settings.position.x, settings.position.y), (10.0, 375.0));

    let skills = &settings.profiles[0].skills;
    assert_eq!(skills.len(), 3);
    assert_eq!(skills[0].seconds, 15, "of the skill itself");
    let mut ids: Vec<&String> = skills.iter().map(|skill| &skill.id).collect();
    ids.dedup();
    assert!(ids.len() == 3 && ids.iter().all(|id| !id.is_empty()));
    assert!(!settings.profiles[0].id.is_empty());

    let written = settings.to_value();
    assert_eq!(written["future"], json!({"a": 1}));
    assert_eq!(written["look"]["shine"], 3);
    assert_eq!(written["position"]["z"], 2);
    assert_eq!(written["profiles"][0]["color"], "red");
    assert_eq!(written["profiles"][0]["skills"][0]["note"], "mine");
    assert_eq!(written["clear_key"], "SomethingNew");
    let any = (0..=0x101).map(|code| Press { code, modifiers: 0 });
    assert!(any
        .into_iter()
        .all(|press| !settings.clear_key.matches(press, true)));
    assert_eq!(Settings::from_value(&written), settings, "stable");
}

#[test]
fn every_setting_can_be_changed_and_is_still_there_afterwards() {
    let (app_data, path) = folder("change");
    let store = Store::open(&app_data);
    let changes = object(json!({
        "enabled": true, "next_key": "Num1", "prev_key": "Ctrl+F1",
        "clear_key": "Escape", "clear_ignore": ["I", "C"], "clear_on_leave": false,
        "loose_modifiers": true, "follow_scale": false, "per_account": false,
        "position_by": "profile", "target_window": "acc-1",
        "look": {
            "icon": 140, "effect": "bar", "show_timer": false, "timer_font": 36,
            "timer_pos": "tl", "minutes": true, "show_key": true, "key_font": 8,
            "key_pos": "br", "show_name": true, "background": 100,
        },
    }));
    for (name, value) in &changes {
        store.change(&object(json!({ name: value }))).unwrap();
        store.save().unwrap();
        let read = Store::open(&app_data).settings().to_value();
        assert_eq!(&read[name], value, "{name}");
    }
    for (name, value) in object(json!({"icon": 60, "minutes": false})) {
        store
            .change(&object(json!({"look": { &name: value }})))
            .unwrap();
        assert_eq!(store.settings().to_value()["look"][&name], value);
    }
    let look = store.settings().look.clone();
    assert_eq!((look.effect, look.timer_pos), (Effect::Bar, Corner::Tl));

    let before = store.settings();
    for wrong in [
        json!({"look": {"icon": 81}}),
        json!({"look": 3}),
        json!({"next_key": 3}),
        json!({"profiles": {}}),
        json!({"follow_scale": "no"}),
    ] {
        assert!(store.change(&object(wrong)).is_err());
    }
    assert_eq!(store.settings(), before);
    assert!(path.is_file());
    std::fs::remove_dir_all(app_data).unwrap();
}

#[test]
fn the_page_cannot_undo_what_happened_in_the_game() {
    let (app_data, _) = folder("page");
    let store = Store::open(&app_data);
    let profiles = example()["profiles"].clone();
    store
        .change(&object(json!({ "profiles": profiles })))
        .unwrap();
    store.change_in_memory(|settings| {
        settings.general.position_by = PositionBy::Profile;
        settings.choose("acc-2", 1);
        settings.choose("", 1);
        let mut place = settings.position.clone();
        place.x = 50.0;
        settings.set_place("", "p1", place);
    });

    // The page still has the profiles from before, and puts one in front.
    let mut stale = profiles.as_array().unwrap().clone();
    stale.insert(0, json!({"id": "p0", "name": "new"}));
    stale[1]["name"] = json!("other");
    store
        .change(&object(json!({
            "profiles": stale, "active": 0, "account_profiles": {}, "position": {"x": 1},
        })))
        .unwrap();
    let settings = store.settings();
    assert_eq!(settings.profiles[1].name, "other");
    assert_eq!(settings.place("", "p1").x, 50.0);
    assert_eq!(settings.account_profiles["acc-2"], "p2");
    assert_eq!(settings.profiles[settings.active].id, "p2", "the same one");
    assert_eq!(settings.position.x, 225.0);
    std::fs::remove_dir_all(app_data).unwrap();
}

#[test]
fn positions_are_kept_apart_and_come_back() {
    let mut settings = Settings::from_value(&example());
    let at = |x: f64, settings: &Settings| {
        let mut place = settings.position.clone();
        place.x = x;
        place
    };
    let shared = settings.position.clone();
    settings.general.position_by = PositionBy::Account;
    assert_eq!(settings.own_place("acc-1", "p1"), None);
    assert_eq!(settings.place("acc-1", "p1"), &shared);
    settings.set_place("acc-1", "p1", at(1.0, &settings));
    settings.set_place("", "p1", at(2.0, &settings));
    assert_eq!(settings.position.x, 2.0, "unknown accounts share");
    settings.general.position_by = PositionBy::Profile;
    settings.set_place("acc-1", "p2", at(3.0, &settings));
    settings.general.position_by = PositionBy::Shared;
    assert_eq!(settings.place("acc-1", "p2").x, 2.0);
    settings.general.position_by = PositionBy::Profile;
    assert_eq!(settings.place("acc-9", "p2").x, 3.0);
    settings.general.position_by = PositionBy::Account;
    assert_eq!(settings.place("acc-1", "p2").x, 1.0);
    assert_eq!(Settings::from_value(&settings.to_value()), settings);
}

#[test]
fn damaged_files_are_kept_aside_and_never_stop_the_program() {
    for (name, content) in [
        ("empty", &b""[..]),
        ("cut", br#"{"enabled": tr"#),
        ("list", b"[1, 2]"),
        ("bytes", b"\xFF\xFE\x00\x01"),
    ] {
        let (app_data, path) = folder(name);
        std::fs::write(&path, content).unwrap();
        let store = Store::open(&app_data);
        assert_eq!(*store.settings(), Settings::default(), "{name}");
        let kept: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(kept.len(), 1, "{name}");
        assert_ne!(kept[0], path);
        assert_eq!(std::fs::read(&kept[0]).unwrap(), content);
        store.change(&object(json!({"enabled": true}))).unwrap();
        store.save().unwrap();
        assert!(Store::open(&app_data).settings().enabled);
        std::fs::remove_dir_all(app_data).unwrap();
    }
    let (app_data, path) = folder("none");
    assert_eq!(*Store::open(&app_data).settings(), Settings::default());
    assert!(!path.exists(), "nothing is written unasked");
    let marked = [b"\xEF\xBB\xBF", br#"{"enabled": true}"#.as_slice()].concat();
    std::fs::write(&path, marked).unwrap();
    assert!(Store::open(&app_data).settings().enabled);
    std::fs::remove_dir_all(app_data).unwrap();
}

#[test]
fn a_skill_keeps_its_keys_as_written() {
    let settings = Settings::from_value(&example());
    let skill = &settings.profiles[0].skills[1];
    assert_eq!(skill.key, Shortcut::parse("Middle"));
    assert_eq!(skill.key2.short(), "W↑");
}

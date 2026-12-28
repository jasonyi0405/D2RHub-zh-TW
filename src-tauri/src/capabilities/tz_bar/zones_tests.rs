use super::zones::*;
use crate::capabilities::game_overlay::Language::{self, English, Simplified, Traditional};

/// 2026-12-24, in the middle of the event.
const DURING_EVENT: i64 = 1_798_129_400;

fn favorites() -> Favorites {
    Favorites::new(&DEFAULT_FAVORITES.map(str::to_string))
}

fn cn(names: &[&str], start: i64, end: i64) -> Zone {
    Zone::cn(
        names.iter().map(|name| name.to_string()).collect(),
        start,
        end,
    )
}

fn title(zone: Option<&Zone>, language: Language) -> String {
    zone.map_or("-".to_string(), |zone| zone.title(&favorites(), language))
}

fn hourly() -> Vec<Zone> {
    vec![
        cn(&["亡者大殿"], 3600, 7199),
        cn(&["鲜血荒地", "邪恶洞穴"], 0, 3599),
    ]
}

/// The next round comes first in the answer, as the server sends it.
const TWO: &str = r#"[
    {"time":3600,"zone_name":["Halls_of_the_Dead"],"end_time":5400},
    {"time":1800,"zone_name":["Blood_Moor","Den_of_Evil"],"end_time":3600}
]"#;

/// The real answer during the event, and the public copy that stopped there.
const EVENT: &str = r#"[{"time": 1797361200, "zone_name": ["Tristram", "Cathedral", "Catacombs",
    "Inner_Cloister", "Secret_Cow_Level", "Durance_of_Hate", "Chaos_Sanctuary",
    "Nihlathaks_Temple", "Halls_of_Anguish", "Halls_of_Pain", "Halls_of_Vaught",
    "Worldstone_Keep", "Throne_of_Destruction", "Worldstone_Chamber"],
    "tier-exp": "", "area_id": 32, "end_time": 1799261999}]"#;
const PUBLIC: &str = r#"[
    {"time":1797395400,"zone_name":["Catacombs_Level_1","Catacombs_Level_2","Tristram",
        "The_Worldstone_Keep_Level_1"],"end_time":1797397200},
    {"time":1797393600,"zone_name":["Catacombs_Level_1","Catacombs_Level_2","Tristram",
        "The_Worldstone_Keep_Level_1"],"end_time":1797395400},
    {"time":1797361200,"zone_name":["Tristram","Cathedral","Catacombs"],"end_time":1799261999}
]"#;

#[test]
fn a_long_event_of_the_china_source_counts_total_minutes() {
    let zones = [cn(
        &["崔斯特姆", "大教堂", "地下墓穴"],
        1_797_361_200,
        1_799_261_999,
    )];
    let picked = pick(&zones, DURING_EVENT);
    assert_eq!(
        title(picked.current, Traditional),
        "★ 崔斯特姆, 大教堂 及其他 1 個"
    );
    assert_eq!(picked.next, None);
    assert_eq!(picked.time_left(DURING_EVENT), "18876:40");
    assert_eq!((picked.progress(DURING_EVENT) * 1000.0).round(), 404.0);
}

#[test]
fn rounds_change_by_time_and_the_next_one_moves_up() {
    let zones = hourly();
    let picked = pick(&zones, 1800);
    assert_eq!(title(picked.current, Traditional), "鮮血荒地, 邪惡洞窟");
    assert_eq!(title(picked.next, Traditional), "★ 死亡之殿");
    assert_eq!(picked.time_left(1800), "30:00");
    assert_eq!(picked.progress(1800), 0.5);
    assert_eq!(pick(&zones, 3600 - 65).time_left(3600 - 65), "01:05");
    assert_eq!(pick(&zones, 3599).time_left(3599), "00:01");

    let changed = pick(&zones, 3600);
    assert_eq!(title(changed.current, Traditional), "★ 死亡之殿");
    assert_eq!(changed.next, None);

    let over = pick(&zones, 9000);
    assert_eq!((over.current, over.next), (None, None));
    assert_eq!(over.time_left(9000), "00:00");
    assert_eq!(over.progress(9000), 0.0);
}

#[test]
fn a_gap_before_the_next_round_counts_down_to_it() {
    let zones = [cn(&["鲜血荒地"], 1000, 1999)];
    let picked = pick(&zones, 400);
    assert_eq!(picked.current, None);
    assert_eq!(picked.time_left(400), "10:00");
    assert_eq!(picked.progress(400), 0.0);
}

#[test]
fn both_name_tables_are_complete_and_official() {
    assert_eq!(table_sizes(), (146, 150));
    let name = |simplified: &str, language| cn(&[simplified], 0, 1).places(language).remove(0);
    for (simplified, traditional, english) in [
        ("神秘的奶牛关", "秘密乳牛關", "The Secret Cow Level"),
        ("塔·拉夏之墓", "塔拉夏的古墓", "Tal Rasha's Tomb"),
        ("混沌避难所", "混沌魔殿", "The Chaos Sanctuary"),
    ] {
        assert_eq!(name(simplified, Traditional), traditional);
        assert_eq!(name(simplified, Simplified), simplified);
        assert_eq!(name(simplified, English), english);
    }
    // Only a place missing from the table is converted by character.
    assert_eq!(name("测试区域", Traditional), "測試區域");
    assert_eq!(name("洞穴", Traditional), "洞穴");
}

#[test]
fn every_default_favorite_is_a_known_place() {
    for code in DEFAULT_FAVORITES {
        assert!(is_known_code(code), "{code}");
        assert_eq!(normalize_code(code), code);
    }
    assert!(!cn(&["大教堂"], 0, 1).is_favorite(&favorites()));
    let mut places: Vec<String> = favorite_choices()
        .into_iter()
        .filter(|place| {
            place
                .codes
                .iter()
                .any(|code| DEFAULT_FAVORITES.contains(&code.as_str()))
        })
        .map(|place| place.names["zh-TW"].clone())
        .collect();
    places.sort();
    let mut expected = [
        "地穴",
        "地下墓穴",
        "秘密乳牛關",
        "黑色荒地",
        "塔拉夏的古墓",
        "塔拉夏的密室",
        "死亡之殿",
        "秘法聖殿",
        "賢者之谷",
        "剝皮叢林",
        "崔凡克",
        "憎恨囚牢",
        "混沌魔殿",
        "世界之石大殿",
        "世界之石要塞",
        "先祖之路",
        "尼拉塞克的神殿",
        "毀滅王座",
    ];
    expected.sort_unstable();
    assert_eq!(places, expected);
}

#[test]
fn single_floors_of_the_china_source_count_as_the_favorite_place() {
    for floor in ["深坑一层", "深坑二层", "憎恨囚牢一层"] {
        let zone = cn(&[floor], 0, 1);
        let traditional = zone.places(Traditional);
        assert!(zone.is_favorite(&favorites()), "{floor} {traditional:?}");
    }
}

#[test]
fn the_answer_of_d2tz_is_read_by_time() {
    let zones = parse_d2tz(TWO).unwrap();
    let picked = pick(&zones, 1800);
    assert_eq!(title(picked.current, Traditional), "鮮血荒地, 邪惡洞窟");
    assert_eq!(title(picked.current, Simplified), "精华荒地, 邪恶洞穴");
    assert_eq!(title(picked.current, English), "Blood Moor, Den of Evil");
    assert_eq!(title(picked.next, Traditional), "★ 死亡之殿");
    assert_eq!(picked.time_left(1800), "30:00");
    assert_eq!(pick(&zones, 2700).progress(2700), 0.5);
    let changed = pick(&zones, 3600);
    assert_eq!(title(changed.current, Traditional), "★ 死亡之殿");
    assert_eq!(changed.next, None);
}

#[test]
fn an_end_on_the_minute_and_an_end_on_the_last_second_mean_the_same() {
    let event = |end: i64| {
        let body = format!(
            r#"[{{"time":1797361200,"zone_name":["Tristram","Cathedral","Catacombs"],"end_time":{end}}}]"#
        );
        parse_d2tz(&body).unwrap()
    };
    assert_eq!(event(1_799_262_000), event(1_799_261_999));
    let zones = parse_d2tz(EVENT).unwrap();
    let picked = pick(&zones, DURING_EVENT);
    assert_eq!(
        title(picked.current, Traditional),
        "★ 崔斯特姆, 大教堂 及其他 12 個"
    );
    assert_eq!(
        title(picked.current, English),
        "★ Tristram, Cathedral and 12 more"
    );
    assert_eq!(picked.next, None);
    assert_eq!(picked.time_left(DURING_EVENT), "18876:40");
    assert_eq!(picked.current.unwrap().end, 1_799_261_999);
}

#[test]
fn an_event_wins_over_the_rounds_it_overlaps() {
    let zones = parse_d2tz(PUBLIC).unwrap();
    assert_eq!(
        title(pick(&zones, DURING_EVENT).current, Traditional),
        "★ 崔斯特姆, 大教堂 及其他 1 個"
    );
    let picked = pick(&zones, 1_797_394_800);
    assert_eq!(picked.time_left(1_797_394_800), "31120:00");
    assert_eq!(picked.next, None);
    assert_eq!(pick(&zones, 1_799_262_000).current, None);
}

#[test]
fn codes_are_matched_however_they_are_spelled() {
    let zones = parse_d2tz(PUBLIC).unwrap();
    let round = &zones[1];
    assert_eq!(
        round.places(Traditional),
        ["地下墓穴", "崔斯特姆", "世界之石要塞"]
    );
    assert!(round.is_favorite(&favorites()));

    // The second item has no end; it ends where the later one starts.
    let zones = parse_d2tz(
        r#"[{"time":3600,"zone_name":["Pit"]},{"time":1800,"zone_name":
            ["The_Ancients_Way","Valley_Of_Snakes","Ancients_Way","New_Zone"]}]"#,
    )
    .unwrap();
    let picked = pick(&zones, 1800);
    assert_eq!(picked.time_left(1800), "30:00");
    let current = picked.current.unwrap();
    assert_eq!(
        current.places(Traditional),
        ["先祖之路", "群蛇峽谷", "New Zone"]
    );
    assert!(current.is_favorite(&favorites()));
    assert_eq!(pick(&zones, 3600).time_left(3600), "30:00");
}

#[test]
fn errors_of_the_server_are_told_apart() {
    let error = |message: &str| {
        parse_d2tz(&format!(r#"{{"status":"error","message":"{message}"}}"#)).unwrap_err()
    };
    for (message, problem, text) in [
        (
            "Token has expired",
            TokenProblem::Expired,
            "API Token 已過期",
        ),
        (
            "token is required",
            TokenProblem::Required,
            "請填入 API Token",
        ),
        ("invalid token", TokenProblem::Invalid, "API Token 無效"),
    ] {
        assert_eq!(error(message), ParseError::Token(problem));
        assert_eq!(problem.text(Traditional), text);
    }
    assert_eq!(error("Internal server error"), ParseError::Format);
    for body in ["", "<html>", "1", "null", r#"[{"time":1}]"#, "[1]"] {
        assert_eq!(parse_d2tz(body), Err(ParseError::Format), "{body}");
    }
    assert_eq!(parse_d2tz("[]"), Ok(Vec::new()));
}

#[test]
fn only_the_favorite_places_are_named_in_a_reminder() {
    let zones = parse_d2tz(EVENT).unwrap();
    let named = zones[0].favorite_places(&favorites(), Simplified);
    assert_eq!(named.len(), 8);
    assert!(!named.contains(&"大教堂".to_string()));
}

/// Every text exists in the three languages and in its own script.
#[test]
fn choices_are_complete_in_three_languages() {
    let choices = favorite_choices();
    assert!(choices.len() > 90, "{}", choices.len());
    for place in &choices {
        assert!(!place.codes.is_empty());
        for language in ["zh-TW", "zh-CN", "en-US"] {
            assert!(!place.names[language].trim().is_empty(), "{place:?}");
        }
        assert!(place.names["en-US"].is_ascii(), "{place:?}");
    }
    let mut titles: Vec<&String> = choices.iter().map(|place| &place.names["zh-TW"]).collect();
    let all = titles.len();
    titles.sort();
    titles.dedup();
    assert_eq!(titles.len(), all, "two rows must not look the same");
}

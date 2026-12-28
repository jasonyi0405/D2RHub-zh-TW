use super::alerts::*;
use super::source::Feed;
use super::zones::{Favorites, Zone, ZoneNames};
use crate::capabilities::game_overlay::Language::{English, Simplified, Traditional};

const ROUND: i64 = 1800;

fn zone(code: &str, round: i64) -> Zone {
    Zone {
        names: ZoneNames::Codes(vec![code.to_string()]),
        start: round * ROUND,
        end: (round + 1) * ROUND - 1,
    }
}

fn favorites() -> Favorites {
    Favorites::new(&["chaos_sanctuary".to_string()])
}

/// Every alert between two moments while the data stays as it is.
fn run(alerts: &mut Alerts, zones: &[Zone], from: i64, to: i64) -> Vec<(i64, Vec<Occasion>)> {
    let feed = Feed {
        zones: zones.to_vec(),
        ..Feed::default()
    };
    (from..to)
        .filter_map(|now| {
            let alert = alerts.observe(now, &feed.pick(now), &favorites())?;
            let occasions = alert.occasions.iter().map(|(occasion, _)| *occasion);
            Some((now, occasions.collect()))
        })
        .collect()
}

#[test]
fn a_favorite_is_announced_when_queued_five_minutes_before_and_when_it_starts() {
    let mut alerts = Alerts::default();
    let zones = [
        zone("blood_moor", 0),
        zone("cold_plains", 1),
        zone("chaos_sanctuary", 2),
        zone("blood_moor", 3),
    ];
    // Data for the following round arrives one minute into each round.
    assert_eq!(run(&mut alerts, &zones[..2], 10, ROUND + 60), []);
    assert_eq!(
        run(&mut alerts, &zones[..3], ROUND + 60, 2 * ROUND + 60),
        [
            (ROUND + 60, vec![Occasion::Queued]),
            (2 * ROUND - 300, vec![Occasion::Soon]),
            (2 * ROUND, vec![Occasion::Started]),
        ]
    );
    assert_eq!(run(&mut alerts, &zones, 2 * ROUND + 60, 4 * ROUND), []);
    // The same data fetched again announces nothing a second time.
    assert_eq!(run(&mut alerts, &zones[1..3], 2 * ROUND, 3 * ROUND), []);
}

#[test]
fn starting_up_announces_once_for_both_names() {
    let zones = [zone("chaos_sanctuary", 0), zone("chaos_sanctuary", 1)];
    let feed = Feed {
        zones: zones.to_vec(),
        ..Feed::default()
    };
    let mut alerts = Alerts::default();
    let alert = alerts.observe(100, &feed.pick(100), &favorites()).unwrap();
    assert!(alert.current && alert.next);
    assert_eq!(alert.occasions.len(), 2);
    assert_eq!(alerts.observe(101, &feed.pick(101), &favorites()), None);
}

#[test]
fn a_round_first_heard_of_late_is_not_announced_twice() {
    let zones = [zone("blood_moor", 0), zone("chaos_sanctuary", 1)];
    let mut alerts = Alerts::default();
    assert_eq!(
        run(&mut alerts, &zones, ROUND - 120, ROUND + 100),
        [
            (ROUND - 120, vec![Occasion::Queued]),
            (ROUND, vec![Occasion::Started]),
        ]
    );
}

#[test]
fn waking_up_does_not_claim_five_minutes_that_are_over() {
    let zones = [zone("blood_moor", 0), zone("chaos_sanctuary", 1)];
    let mut alerts = Alerts::default();
    assert_eq!(run(&mut alerts, &zones, 10, 12).len(), 1);
    assert_eq!(run(&mut alerts, &zones, ROUND - 100, ROUND), []);
}

#[test]
fn a_long_event_reminds_only_at_the_start() {
    let event = Zone {
        end: 40 * 24 * 3600,
        ..zone("chaos_sanctuary", 0)
    };
    let mut alerts = Alerts::default();
    assert_eq!(
        run(&mut alerts, &[event], 1000, 1000 + 24 * 3600),
        [(1000, vec![Occasion::Started])]
    );
}

#[test]
fn sentences_follow_the_language() {
    let zone = Zone {
        names: ZoneNames::Codes(vec!["Cathedral".to_string(), "Chaos_Sanctuary".to_string()]),
        start: 0,
        end: 1799,
    };
    for (occasion, language, text) in [
        (Occasion::Started, Traditional, "最愛場景混沌魔殿，已經開始"),
        (
            Occasion::Soon,
            Traditional,
            "最愛場景混沌魔殿，五分鐘後開始",
        ),
        (Occasion::Queued, Traditional, "下一個是最愛場景混沌魔殿"),
        (
            Occasion::Started,
            Simplified,
            "最爱场景混沌避难所，已经开始",
        ),
        (
            Occasion::Soon,
            Simplified,
            "最爱场景混沌避难所，五分钟后开始",
        ),
        (Occasion::Queued, Simplified, "下一个是最爱场景混沌避难所"),
        (
            Occasion::Started,
            English,
            "Favorite zone The Chaos Sanctuary has started",
        ),
        (
            Occasion::Soon,
            English,
            "Favorite zone The Chaos Sanctuary starts in five minutes",
        ),
        (
            Occasion::Queued,
            English,
            "Next is favorite zone The Chaos Sanctuary",
        ),
    ] {
        assert_eq!(sentence(occasion, &zone, &favorites(), language), text);
    }
}

#[cfg(target_os = "windows")]
#[test]
fn a_voice_is_chosen_by_language_and_never_the_wrong_one() {
    use super::sound::probe::{best, chime};
    let game_pc = [("David", "409"), ("Hanhan", "404"), ("Zira", "409")];
    assert_eq!(best(&game_pc, Traditional).unwrap(), "Hanhan");
    assert_eq!(best(&game_pc, Simplified).unwrap(), "Hanhan");
    assert_eq!(best(&game_pc, English).unwrap(), "David");
    assert_eq!(best(&[("Huihui", "804")], Traditional).unwrap(), "Huihui");
    assert_eq!(best(&[("Hazel", "809;9")], English).unwrap(), "Hazel");
    assert_eq!(best(&[("Hanhan", "404")], English), None);
    assert_eq!(best(&[("David", "409")], Traditional), None);

    let chime = chime();
    assert_eq!(&chime[..4], b"RIFF");
    let samples = chime[44..].as_chunks::<2>().0;
    let loudest = samples
        .iter()
        .map(|sample| i16::from_le_bytes(*sample).unsigned_abs())
        .max()
        .unwrap();
    assert!((3_000..20_000).contains(&loudest), "{loudest}");
}

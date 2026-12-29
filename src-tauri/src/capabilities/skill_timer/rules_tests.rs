//! The rules of counting, keys, profiles, accounts, leaving and placing.

use super::catalog;
use super::keys::{Press, Shortcut, ALT, CTRL, SHIFT, WHEEL_DOWN, WHEEL_UP};
use super::leave::{Address, Change, Connection, LeaveDetector};
use super::look;
use super::place::{Base, Place};
use super::settings::{Profile, Settings, Skill};
use super::timers::{flash_is_on, Cleared, Event, Gamer, Timers};
use crate::capabilities::game_overlay::geometry::Rect;

const BATTLE_COMMAND: &str = "battle command";
const BATTLE_ORDERS: &str = "battle orders";
const FROZEN_ARMOR: &str = "frozen armor";
const SHIVER_ARMOR: &str = "shiver armor";
const DRAGON_TAIL: &str = "dragon tail";
const FADE: &str = "fade";

fn skill(id: &str, number: u32, key: &str, key2: &str) -> Skill {
    Skill {
        id: id.to_string(),
        skill: number,
        key: Shortcut::parse(key),
        key2: Shortcut::parse(key2),
        seconds: catalog::skill(number).unwrap().seconds,
        ..Skill::default()
    }
}

fn profile(id: &str, skills: Vec<Skill>) -> Profile {
    let mut profile = Profile {
        skills,
        ..Profile::default()
    };
    profile.fields.id = id.to_string();
    profile.fields.name = id.to_uppercase();
    profile
}

fn settings() -> Settings {
    let mut command = skill(BATTLE_COMMAND, 155, "F9", "");
    let mut orders = skill(BATTLE_ORDERS, 149, "F10", "");
    let mut frozen = skill(FROZEN_ARMOR, 50, "F11", "");
    let mut shiver = skill(SHIVER_ARMOR, 40, "F12", "Shift+F12");
    let tail = skill(DRAGON_TAIL, 270, "Middle", "WheelUp");
    (command.seconds, orders.seconds) = (100, 100);
    (frozen.seconds, shiver.seconds) = (300, 300);
    (frozen.group, shiver.group) = (1, 1);
    Settings {
        profiles: vec![
            profile("a", vec![command, orders, frozen, shiver, tail]),
            profile("b", vec![skill(FADE, 258, "F9", "")]),
            profile("c", Vec::new()),
        ],
        ..Settings::default()
    }
}

/// Keys and time without any window.
struct Bench {
    settings: Settings,
    timers: Timers,
    now: i64,
    sounds: Vec<String>,
    switches: usize,
    /// How many accounts each cast was sent to.
    sent: Vec<usize>,
    /// Another window was chosen for the panel.
    unseen: bool,
}

/// The process of a game, for the accounts whose game is open.
fn game_of(account: &str) -> Option<u32> {
    match account {
        "A" => Some(11),
        "B" => Some(22),
        "C" => Some(44),
        _ => None,
    }
}

fn others(skill: &Skill) -> Vec<Gamer> {
    let gamer = |wanted: &String| {
        let account = if wanted == "main" { "A" } else { wanted };
        let game = game_of(account)?;
        Some(Gamer {
            account: account.to_string(),
            game,
        })
    };
    skill.also.iter().filter_map(gamer).collect()
}

impl Bench {
    fn new(per_account: bool) -> Self {
        let mut settings = settings();
        settings.general.per_account = per_account;
        let mut bench = Self {
            settings,
            timers: Timers::default(),
            now: 100_000,
            sounds: Vec::new(),
            switches: 0,
            sent: Vec::new(),
            unseen: false,
        };
        bench.follow();
        bench
    }

    fn take(&mut self, events: impl IntoIterator<Item = Event>) {
        for event in events {
            match event {
                Event::Switched { account, index } => {
                    self.switches += 1;
                    self.settings.choose(&account, index);
                }
                Event::Warned { id } => self.sounds.push(id),
                Event::Sent { count, .. } => self.sent.push(count),
                Event::Started { .. } | Event::Cleared { .. } => {}
            }
        }
    }

    fn follow(&mut self) {
        let cleared = self.timers.follow(&self.settings);
        self.take(cleared);
    }

    fn down_in(&mut self, account: &str, game: u32, key: &str) {
        let (code, modifiers) = match key {
            "Middle" => (4, 0),
            "WheelUp" => (WHEEL_UP, 0),
            _ => {
                let mut rest = key;
                let mut modifiers = 0;
                for (prefix, flag) in [("Ctrl+", CTRL), ("Shift+", SHIFT), ("Alt+", ALT)] {
                    if let Some(after) = rest.strip_prefix(prefix) {
                        modifiers |= flag;
                        rest = after;
                    }
                }
                let code = match rest {
                    "PageUp" => 0x21,
                    "PageDown" => 0x22,
                    "Escape" => 0x1B,
                    letter if letter.len() == 1 => u16::from(letter.as_bytes()[0]),
                    function => 0x6F + function[1..].parse::<u16>().unwrap(),
                };
                (code, modifiers)
            }
        };
        let press = Press { code, modifiers };
        let account = account.to_string();
        let gamer = Gamer {
            account: account.clone(),
            game,
        };
        let accepts = |skill: &Skill| skill.window.is_empty() || skill.window == account;
        let (settings, now) = (&self.settings, self.now);
        let events = if self.unseen {
            self.timers
                .press_unseen(settings, press, &gamer, accepts, others, now)
        } else {
            self.timers
                .press(settings, press, &gamer, accepts, others, now)
        };
        self.take(events);
    }

    fn down(&mut self, key: &str) {
        self.down_in("1", 1_000, key);
    }

    fn up(&mut self, key: &str) {
        let key = key.rsplit('+').next().unwrap();
        let press = Shortcut::parse(key);
        for code in 0..=WHEEL_DOWN {
            let press_of = Press { code, modifiers: 0 };
            if press.matches(press_of, false) {
                self.timers.release(code);
            }
        }
    }

    fn hit(&mut self, key: &str) {
        self.down(key);
        self.up(key);
    }

    /// `A` and `B` are accounts; the empty one was not started from D2RHub.
    fn hit_in(&mut self, account: &str, key: &str) {
        self.down_in(account, game_of(account).unwrap_or(33), key);
        self.up(key);
    }

    fn tick(&mut self) {
        let events = self.timers.tick(&self.settings, self.now);
        self.take(events);
    }

    fn left_in(&self, account: &str, id: &str) -> Option<i64> {
        self.timers
            .get(&self.settings, account, id)
            .map(|run| run.left(self.now))
    }

    fn left(&self, id: &str) -> Option<i64> {
        self.left_in("1", id)
    }

    fn running(&self) -> usize {
        self.timers.count(&self.settings, "1")
    }

    fn running_in(&self, account: &str) -> usize {
        self.timers.count(&self.settings, account)
    }

    fn clear(&mut self, account: &str) {
        self.timers.clear(&self.settings, account, Cleared::ByKey);
    }

    fn center_in(&self, account: &str) -> Option<&str> {
        let profile = self.settings.profile_for(account)?;
        self.timers
            .center(&self.settings, account, &profile.skills, self.now)
            .map(|(skill, _)| skill.id.as_str())
    }

    /// What others have cast on an account and its own profile lacks.
    fn received_in(&self, account: &str) -> Vec<&str> {
        let profile = self.settings.profile_for(account);
        let shown = profile.map_or(&[][..], |profile| &profile.skills);
        let received = self.timers.received(&self.settings, account, shown);
        received.iter().map(|skill| skill.id.as_str()).collect()
    }

    fn send(&mut self, id: &str, accounts: &[&str]) {
        self.skill(id).also = accounts.iter().map(|it| it.to_string()).collect();
    }

    fn used(&self, account: &str) -> &str {
        self.settings
            .profile_for(account)
            .map_or("-", |profile| &profile.fields.name)
    }

    fn used_by_all(&self) -> String {
        ["A", "B", ""].map(|account| self.used(account)).concat()
    }

    fn skill(&mut self, id: &str) -> &mut Skill {
        self.settings
            .profiles
            .iter_mut()
            .flat_map(|profile| &mut profile.skills)
            .find(|skill| skill.id == id)
            .unwrap()
    }

    /// The profiles on the way when a key is pressed this often.
    fn cycle(&mut self, account: &str, key: &str, times: usize) -> String {
        let mut names = self.used(account).to_string();
        for _ in 0..times {
            self.hit_in(account, key);
            names.push_str(self.used(account));
        }
        names
    }
}

#[test]
fn a_key_starts_its_skill_and_starts_it_over() {
    let mut bench = Bench::new(false);
    assert_eq!(bench.left(BATTLE_COMMAND), None);
    bench.hit("F9");
    assert_eq!(bench.left(BATTLE_COMMAND), Some(100_000));
    assert_eq!(bench.running(), 1, "only that one");
    bench.now += 30_000;
    bench.hit("F9");
    assert_eq!(bench.left(BATTLE_COMMAND), Some(100_000));
    bench.now += 100_000;
    bench.tick();
    assert_eq!(bench.left(BATTLE_COMMAND), None, "over at zero");
}

#[test]
fn holding_a_key_counts_once() {
    let mut bench = Bench::new(false);
    bench.down("F9");
    bench.now += 5_000;
    bench.down("F9");
    assert_eq!(bench.left(BATTLE_COMMAND), Some(95_000));
    bench.up("F9");
    bench.down("F9");
    assert_eq!(bench.left(BATTLE_COMMAND), Some(100_000));
}

#[test]
fn mouse_buttons_and_every_notch_of_the_wheel_count() {
    let mut bench = Bench::new(false);
    bench.hit("Middle");
    assert_eq!(bench.left(DRAGON_TAIL), Some(15_000));
    for wait in [5_000, 1_000] {
        bench.now += wait;
        bench.down("WheelUp");
        assert_eq!(bench.left(DRAGON_TAIL), Some(15_000));
    }
}

#[test]
fn modifiers_have_to_be_the_same_unless_told_otherwise() {
    let mut bench = Bench::new(false);
    bench.hit("Shift+F9");
    assert_eq!(bench.left(BATTLE_COMMAND), None);
    bench.settings.general.loose_modifiers = true;
    bench.hit("Shift+F9");
    assert!(bench.left(BATTLE_COMMAND).is_some());
    bench.settings.general.loose_modifiers = false;
    bench.hit("Shift+F12");
    assert!(bench.left(SHIVER_ARMOR).is_some());
    bench.clear("1");
    bench.hit("Ctrl+Shift+F12");
    assert_eq!(bench.left(SHIVER_ARMOR), None);
}

#[test]
fn a_skill_ends_the_others_of_its_group() {
    let mut bench = Bench::new(false);
    for key in ["F11", "F9", "F12"] {
        bench.hit(key);
    }
    assert_eq!(bench.left(FROZEN_ARMOR), None);
    assert!(bench.left(SHIVER_ARMOR).is_some());
    assert!(bench.left(BATTLE_COMMAND).is_some(), "not in the group");
}

#[test]
fn one_key_may_start_several_skills() {
    let mut bench = Bench::new(false);
    bench.skill(BATTLE_ORDERS).key = Shortcut::parse("F9");
    bench.hit("F9");
    assert_eq!(bench.running(), 2);
}

#[test]
fn profiles_go_round_and_changing_them_clears() {
    let mut bench = Bench::new(false);
    bench.hit("F9");
    bench.hit("PageDown");
    assert_eq!((bench.used("1"), bench.running()), ("B", 0));
    bench.hit("PageUp");
    bench.hit("PageUp");
    assert_eq!(bench.used("1"), "C");
    bench.hit("F9");
    assert_eq!(bench.running(), 0, "an empty profile has no keys");
    bench.hit("PageDown");
    assert_eq!(bench.used("1"), "A");
}

#[test]
fn the_clear_key_waits_after_a_listed_key() {
    let mut bench = Bench::new(false);
    bench.settings.general.clear_key = Shortcut::parse("Escape");
    bench.settings.general.clear_ignore = ["I", "C"].map(Shortcut::parse).to_vec();
    bench.hit("F9");
    bench.hit("Escape");
    assert_eq!(bench.running(), 0);
    for key in ["F9", "I", "Escape"] {
        bench.hit(key);
    }
    assert_eq!(bench.running(), 1);
    bench.hit("Escape");
    assert_eq!(bench.running(), 0);
}

#[test]
fn a_skill_can_listen_to_one_window_only() {
    let mut bench = Bench::new(false);
    bench.skill(BATTLE_COMMAND).window = "2".to_string();
    bench.hit("F9");
    assert_eq!(bench.running(), 0);
    bench.down_in("2", 2_000, "F9");
    assert_eq!(bench.running(), 1);
}

#[test]
fn flashing_sounds_once_and_the_middle_shows_what_ends_first() {
    let mut bench = Bench::new(false);
    for (id, warn) in [(BATTLE_COMMAND, 10), (BATTLE_ORDERS, 30)] {
        let skill = bench.skill(id);
        (skill.warn, skill.center) = (warn, true);
    }
    bench.hit("F9");
    bench.now += 2_000;
    bench.hit("F10");
    bench.now += 69_900;
    bench.tick();
    assert_eq!(bench.center_in("1"), None);
    bench.now += 100;
    bench.tick();
    bench.tick();
    assert_eq!(bench.sounds, [BATTLE_ORDERS]);
    bench.now += 2_000;
    bench.tick();
    bench.tick();
    assert_eq!(bench.sounds.len(), 1, "not again while it flashes");
    assert_eq!(bench.center_in("1"), Some(BATTLE_ORDERS));
    bench.now += 18_000;
    bench.tick();
    assert_eq!(bench.sounds, [BATTLE_ORDERS, BATTLE_COMMAND]);
    assert_eq!(bench.center_in("1"), Some(BATTLE_COMMAND));
    bench.hit("F9");
    assert_eq!(bench.center_in("1"), Some(BATTLE_ORDERS));
    bench.now += 90_000;
    bench.tick();
    assert_eq!(bench.sounds.len(), 3, "again after starting over");

    assert_eq!(
        [0, 499, 500, 1_000].map(flash_is_on),
        [true, true, false, true]
    );
    bench.skill(BATTLE_COMMAND).warn = 0;
    let run = bench.timers.get(&bench.settings, "1", BATTLE_COMMAND);
    let now = bench.now;
    assert!(!run.unwrap().is_warning(bench.skill(BATTLE_COMMAND), now));
}

#[test]
fn changing_settings_does_not_end_timers() {
    let mut bench = Bench::new(false);
    bench.hit("F9");
    bench.hit("F10");
    bench.now += 10_000;
    bench.skill(BATTLE_COMMAND).seconds = 120;
    bench.skill(BATTLE_ORDERS).key = Shortcut::parse("F8");
    bench.settings.look.icon = 140;
    bench.follow();
    assert_eq!(bench.left(BATTLE_COMMAND), Some(110_000));
    assert_eq!(bench.left(BATTLE_ORDERS), Some(90_000));
    bench.settings.profiles[0]
        .skills
        .retain(|skill| skill.id != BATTLE_ORDERS);
    bench.follow();
    assert_eq!(bench.running(), 1, "only a deleted skill is gone");
}

#[test]
fn leaving_a_game_clears_what_was_started_in_it() {
    let mut bench = Bench::new(false);
    bench.hit("F9");
    bench.down_in("2", 2_000, "F11");
    bench.timers.leave(&bench.settings, 1_000, None);
    assert_eq!(bench.left(BATTLE_COMMAND), None);
    assert!(bench.left(FROZEN_ARMOR).is_some());
    bench.settings.general.clear_on_leave = false;
    bench.timers.leave(&bench.settings, 2_000, None);
    assert_eq!(bench.running(), 1);
}

/// It can take until some seconds into the next game to be sure of it.
#[test]
fn what_was_cast_in_the_next_game_stays() {
    let mut bench = Bench::new(false);
    bench.hit("F9");
    let began = bench.now + 10_000;
    bench.now = began + 2_000;
    bench.hit("F11");
    bench.timers.leave(&bench.settings, 1_000, Some(began));
    assert_eq!(bench.left(BATTLE_COMMAND), None);
    assert!(bench.left(FROZEN_ARMOR).is_some());
}

#[test]
fn every_account_keeps_its_own_profile_and_timers() {
    let mut bench = Bench::new(true);
    assert_eq!(bench.used_by_all(), "AAA");
    bench.hit_in("A", "F9");
    assert_eq!(
        ["A", "B", ""].map(|it| bench.left_in(it, BATTLE_COMMAND).is_some()),
        [true, false, false]
    );
    bench.now += 10_000;
    bench.hit_in("B", "F9");
    assert_eq!(
        ["A", "B"].map(|it| bench.left_in(it, BATTLE_COMMAND)),
        [Some(90_000), Some(100_000)]
    );
    bench.hit_in("A", "F11");
    bench.hit_in("B", "F12");
    assert!(bench.left_in("A", FROZEN_ARMOR).is_some(), "own group");
    assert!(bench.left_in("B", SHIVER_ARMOR).is_some());

    bench.hit_in("B", "PageDown");
    assert_eq!(bench.used_by_all(), "ABA");
    assert_eq!((bench.running_in("A"), bench.running_in("B")), (2, 0));
    assert_eq!(bench.switches, 1);
    assert_eq!(bench.settings.account_profiles["B"], "b");
    bench.hit_in("B", "F9");
    assert!(bench.left_in("B", FADE).is_some(), "same key, other skill");
    assert_eq!(bench.left_in("A", BATTLE_COMMAND), Some(90_000));

    bench.hit_in("", "PageUp");
    assert_eq!(bench.used_by_all(), "CBC", "unknown windows share");
    for (account, key) in [
        ("", "PageDown"),
        ("A", "PageDown"),
        ("A", "PageUp"),
        ("", "PageDown"),
    ] {
        bench.hit_in(account, key);
    }
    assert_eq!(bench.used_by_all(), "ABB", "a choice stays");
}

#[test]
fn accounts_that_are_not_shown_count_sound_and_end_all_the_same() {
    let mut bench = Bench::new(true);
    let command = bench.skill(BATTLE_COMMAND);
    (command.warn, command.center) = (10, true);
    bench.hit_in("A", "F9");
    bench.now += 91_000;
    bench.tick();
    assert_eq!(bench.sounds, [BATTLE_COMMAND]);
    assert_eq!(bench.center_in("B"), None);
    assert_eq!(bench.center_in("A"), Some(BATTLE_COMMAND));
    bench.now += 9_000;
    bench.tick();
    assert_eq!(bench.left_in("A", BATTLE_COMMAND), None);
}

#[test]
fn a_cast_also_counts_for_the_accounts_it_is_sent_to() {
    let mut bench = Bench::new(true);
    let left = |bench: &Bench| ["A", "B", "C"].map(|it| bench.left_in(it, BATTLE_ORDERS));
    bench.send(BATTLE_ORDERS, &["main", "A", "B", "not open"]);
    bench.hit_in("B", "F10");
    assert_eq!(left(&bench), [Some(100_000), Some(100_000), None]);
    assert_eq!(bench.sent, [1], "the main account is A, and B cast it");
    bench.now += 10_000;
    bench.hit_in("C", "F10");
    assert_eq!(left(&bench), [Some(100_000); 3], "cast again");
    assert_eq!(bench.sent, [1, 2]);
    bench.now += 10_000;
    bench.hit_in("C", "F9");
    assert_eq!(bench.left_in("A", BATTLE_COMMAND), None, "not sent");

    bench.timers.leave(&bench.settings, 44, None);
    let kept = [Some(90_000), Some(90_000), None];
    assert_eq!(left(&bench), kept, "it lasts when its caster leaves");
    assert!(bench.timers.games().all(|game| [11, 22].contains(&game)));
    bench.timers.leave(&bench.settings, 11, None);
    assert_eq!(left(&bench), [None, Some(90_000), None]);

    bench.settings.general.per_account = false;
    bench.follow();
    bench.hit_in("C", "F10");
    assert_eq!(bench.sent, [1, 2], "one timer for everybody is enough");
}

#[test]
fn what_others_cast_stays_apart_from_an_accounts_own_profile() {
    let mut bench = Bench::new(true);
    bench.send(BATTLE_ORDERS, &["A"]);
    bench.send(SHIVER_ARMOR, &["A"]);
    bench.settings.general.clear_key = Shortcut::parse("Escape");
    bench.hit_in("A", "F9");
    bench.hit_in("A", "F11");
    bench.hit_in("B", "F10");
    assert_eq!(bench.received_in("A"), [""; 0], "its profile has the skill");
    bench.hit_in("A", "PageDown");
    assert_eq!(bench.received_in("A"), [BATTLE_ORDERS]);
    assert_eq!(bench.running_in("A"), 1, "only its own are cleared");
    bench.follow();
    assert_eq!(bench.running_in("A"), 1);
    bench.hit_in("B", "F12");
    assert_eq!(bench.received_in("A"), [BATTLE_ORDERS, SHIVER_ARMOR]);
    bench.send(FROZEN_ARMOR, &["A"]);
    bench.hit_in("B", "F11");
    assert_eq!(bench.received_in("A"), [BATTLE_ORDERS, FROZEN_ARMOR]);

    bench.settings.profiles.truncate(1);
    bench.settings.profiles[0].fields.accounts = vec!["B".to_string()];
    bench.follow();
    assert_eq!(bench.used("A"), "-");
    assert_eq!(bench.received_in("A"), [BATTLE_ORDERS, FROZEN_ARMOR]);
    bench.skill(BATTLE_ORDERS).seconds = 120;
    bench.send(FROZEN_ARMOR, &["C"]);
    bench.follow();
    assert_eq!(bench.received_in("A"), [BATTLE_ORDERS], "no longer sent");
    assert_eq!(bench.left_in("A", BATTLE_ORDERS), Some(120_000));
    bench.hit_in("A", "Escape");
    assert_eq!((bench.running_in("A"), bench.running_in("B")), (0, 2));
}

/// A player with a weapon that grants Battle Orders, and a barbarian.
#[test]
fn of_the_same_skill_only_the_last_cast_counts() {
    const OWN: &str = "own orders";
    const SPARE: &str = "spare orders";
    let mut bench = Bench::new(true);
    bench.send(BATTLE_ORDERS, &["A"]);
    bench.skill(BATTLE_ORDERS).seconds = 760;
    let weak = |id, key| Skill {
        seconds: 150,
        ..skill(id, 149, key, "")
    };
    bench.settings.profiles[1].skills = vec![weak(OWN, "F7"), weak(SPARE, "F8")];
    bench.settings.choose("A", 1);
    bench.follow();
    let icons = |bench: &Bench| {
        let own = &bench.settings.profile_for("A").unwrap().skills;
        let shown = own
            .iter()
            .map(|it| bench.timers.cast_as(&bench.settings, "A", own, it));
        shown
            .map(|it| bench.left_in("A", &it.id))
            .collect::<Vec<_>>()
    };

    bench.hit_in("A", "F7");
    assert_eq!(icons(&bench), [Some(150_000), None]);
    bench.now += 5_000;
    bench.hit_in("B", "F10");
    assert_eq!(icons(&bench), [Some(760_000), None], "the later one");
    assert_eq!(bench.received_in("A"), [""; 0], "no icon of its own");
    assert_eq!((bench.running_in("A"), bench.running_in("B")), (1, 1));

    bench.now += 5_000;
    for (key, wanted) in [
        ("F7", [Some(150_000), None]),
        ("F8", [Some(150_000), Some(150_000)]),
    ] {
        bench.hit_in("A", key);
        assert_eq!(icons(&bench), wanted, "{key}: its own are kept apart");
    }
    assert_eq!(bench.left_in("B", BATTLE_ORDERS), Some(755_000));
    bench.hit_in("B", "F10");
    assert_eq!(icons(&bench), [Some(760_000), None], "instead of both");

    // Without an icon for it, it gets one of its own again.
    bench.hit_in("A", "PageDown");
    assert_eq!(bench.received_in("A"), [BATTLE_ORDERS]);
    bench.hit_in("A", "PageUp");
    assert_eq!(icons(&bench), [Some(760_000), None]);
    bench.now += 760_000;
    bench.tick();
    assert_eq!(icons(&bench), [None, None]);
}

#[test]
fn a_cast_that_several_accounts_see_sounds_once() {
    let mut bench = Bench::new(true);
    bench.send(BATTLE_ORDERS, &["A", "C"]);
    bench.hit_in("B", "F10");
    bench.now += 95_000;
    bench.tick();
    bench.tick();
    assert_eq!(bench.sounds, [BATTLE_ORDERS]);
    bench.now += 5_000;
    bench.tick();
    assert!(!bench.timers.is_running());
}

#[test]
fn a_window_without_a_panel_still_counts_for_others() {
    let mut bench = Bench::new(true);
    bench.send(BATTLE_ORDERS, &["main"]);
    bench.unseen = true;
    for key in ["F9", "F10", "PageDown"] {
        bench.hit_in("B", key);
    }
    assert_eq!((bench.running_in("A"), bench.running_in("B")), (1, 0));
    assert_eq!(bench.used("B"), "A", "its keys do nothing else");
    bench.down_in("B", 22, "F10");
    bench.now += 5_000;
    bench.down_in("B", 22, "F10");
    assert_eq!(bench.left_in("A", BATTLE_ORDERS), Some(95_000), "held");
}

#[test]
fn clearing_and_leaving_stay_within_one_account() {
    let mut bench = Bench::new(true);
    bench.settings.general.clear_key = Shortcut::parse("Escape");
    bench.settings.general.clear_ignore = vec![Shortcut::parse("I")];
    for (account, key) in [("A", "F9"), ("B", "F9"), ("A", "I"), ("B", "Escape")] {
        bench.hit_in(account, key);
    }
    assert_eq!((bench.running_in("A"), bench.running_in("B")), (1, 0));
    bench.hit_in("A", "Escape");
    assert_eq!(bench.running_in("A"), 1, "its own last key was listed");
    bench.hit_in("B", "F9");
    bench.timers.leave(&bench.settings, 22, None);
    assert_eq!((bench.running_in("A"), bench.running_in("B")), (1, 0));

    bench.clear("A");
    bench.skill(BATTLE_COMMAND).window = "B".to_string();
    bench.hit_in("A", "F9");
    assert_eq!(bench.running_in("A"), 0, "meant for another account");
}

#[test]
fn deleted_profiles_and_skills_leave_the_rest_alone() {
    let mut bench = Bench::new(true);
    bench.hit_in("A", "F9");
    bench.hit_in("A", "F10");
    bench.settings.profiles[0]
        .skills
        .retain(|skill| skill.id != BATTLE_ORDERS);
    bench.follow();
    assert!(bench.left_in("A", BATTLE_COMMAND).is_some());
    assert_eq!(bench.left_in("A", BATTLE_ORDERS), None);

    bench.hit_in("B", "PageDown");
    assert_eq!(bench.used("B"), "B");
    bench.settings.profiles.remove(1);
    bench.follow();
    assert_eq!(bench.used("B"), bench.used(""), "back to the shared one");
}

#[test]
fn without_separate_accounts_everything_is_shared() {
    let mut bench = Bench::new(true);
    bench.hit_in("B", "PageDown");
    bench.hit_in("A", "F9");
    bench.settings.general.per_account = false;
    bench.follow();
    assert_eq!(bench.running_in("A"), 0, "the switch clears");
    assert_eq!(bench.used_by_all(), "AAA");
    bench.hit_in("A", "PageDown");
    assert_eq!(bench.used_by_all(), "BBB");
    bench.settings.general.per_account = true;
    bench.follow();
    assert_eq!(bench.settings.account_profiles["B"], "b", "still known");
}

#[test]
fn accounts_only_go_through_their_own_profiles() {
    let mut bench = Bench::new(true);
    bench.settings.profiles.push(profile("d", Vec::new()));
    let accounts = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
    bench.settings.profiles[1].fields.accounts = accounts(&["B"]);
    bench.settings.profiles[2].fields.accounts = accounts(&["A", "B"]);
    assert_eq!(bench.cycle("A", "PageDown", 3), "ACDA");
    assert_eq!(bench.cycle("B", "PageDown", 4), "ABCDA");
    assert_eq!(bench.cycle("A", "PageUp", 3), "ADCA");
    assert_eq!(bench.cycle("", "PageDown", 4), "ABCDA");

    let choices = &mut bench.settings.general.account_profiles;
    choices.insert("A".to_string(), "c".to_string());
    bench.settings.profiles[2].fields.accounts = accounts(&["B"]);
    assert_eq!(bench.used("A"), "A", "no longer allowed: the shared one");
    bench.settings.profiles[0].fields.accounts = accounts(&["B"]);
    assert_eq!(bench.used("A"), "D", "else the first that is");

    bench.settings.profiles[3]
        .skills
        .push(skill("oak sage", 58, "F9", ""));
    bench.hit_in("A", "F9");
    assert_eq!(bench.running_in("A"), 1);
    bench.hit_in("A", "PageDown");
    assert_eq!((bench.used("A"), bench.running_in("A")), ("D", 1));

    bench.settings.profiles[3].fields.accounts = accounts(&["B"]);
    assert_eq!(bench.used("A"), "-");
    bench.hit_in("A", "F9");
    bench.hit_in("A", "PageDown");
    bench.tick();
    bench.follow();
    assert_eq!((bench.running_in("A"), bench.center_in("A")), (0, None));
    bench.settings.general.per_account = false;
    assert_eq!(bench.cycle("A", "PageDown", 4), "ABCDA");
}

fn connection(local_port: u16, remote_port: u16, created: i64) -> Connection {
    Connection {
        local_port,
        remote_port,
        remote: Address::v4([203, 0, 113, local_port as u8]),
        created,
    }
}

/// In the order of a recording from 2026-12-26.
#[test]
fn leaving_a_game_is_seen_in_its_connections() {
    let service = connection(51_565, 1119, 0);
    let lobby = connection(51_575, 443, 2_000);
    let first = connection(52_000, 443, 600_000);
    let second = connection(52_268, 443, 2_700_500);
    let brief = connection(53_000, 443, 2_800_000);
    let new_lobby = connection(54_000, 443, 2_900_500);
    let mut detector = LeaveDetector::default();
    for (open, now, left, what) in [
        (vec![service, lobby], 5_000, false, "in the lobby"),
        (vec![service, lobby, first], 600_500, false, "joined"),
        (vec![service, lobby, first], 2_699_500, false, "playing"),
        (vec![service, lobby], 2_700_000, true, "left"),
        (vec![service, lobby], 2_700_400, false, "told only once"),
        (vec![service, lobby, second], 2_701_000, false, "next game"),
        (vec![service, lobby, second, brief], 2_800_100, false, ""),
        (vec![service, lobby, second], 2_803_000, false, "too short"),
        (vec![service, second], 2_900_000, false, "lost the lobby"),
        (vec![service, second, new_lobby], 2_901_000, false, "again"),
        (vec![service, new_lobby], 3_000_000, true, "left as before"),
        (vec![service, new_lobby, first], 3_001_000, false, "third"),
        (vec![service, new_lobby, second], 3_100_000, true, "to next"),
    ] {
        let change = detector.feed(1, &open, now);
        assert_eq!(matches!(change, Change::Left(_)), left, "{what}");
    }
    assert!(detector.ended(1));
    assert!(!detector.ended(1));

    let mut late = LeaveDetector::default();
    let joined = late.feed(1, &[service, lobby, first], 700_000);
    assert_eq!(joined, Change::Nothing);
    let left = late.feed(1, &[service, lobby], 900_000);
    assert_eq!(left, Change::Left(300_000));
}

/// Feeds what is open from each time on, twice a second, and lists what was told.
fn told(steps: &[(i64, &[Connection])], end: i64) -> Vec<(i64, Change)> {
    let mut detector = LeaveDetector::default();
    let mut told = Vec::new();
    for (index, (from, open)) in steps.iter().enumerate() {
        let until = steps.get(index + 1).map_or(end, |(next, _)| *next);
        for now in (*from..until).step_by(500) {
            let change = detector.feed(1, open, now);
            if change != Change::Nothing {
                told.push((now, change));
            }
        }
    }
    told
}

/// The addresses are those that public tools leave out as well.
#[test]
fn known_services_are_no_games() {
    let at = |address, connection: Connection| Connection {
        remote: Address::v4(address),
        ..connection
    };
    let always = at([34, 117, 122, 6], connection(1, 443, 0));
    let again = at([34, 117, 122, 6], connection(2, 443, 700_000));
    let lobby = at([137, 221, 105, 152], connection(3, 443, 1_000));
    let game = connection(4, 443, 100_000);
    let next = connection(5, 443, 910_000);
    let steps: &[(i64, &[Connection])] = &[
        (2_000, &[always, lobby]),
        (100_000, &[always, lobby, game]),
        (690_000, &[lobby, game]),
        (700_000, &[lobby, game, again]),
        (900_000, &[lobby, again]),
        (910_000, &[lobby, again, next]),
        (950_000, &[lobby, again]),
    ];
    let left = |now, age| (now, Change::Left(age));
    assert_eq!(
        told(steps, 960_000),
        [left(900_000, 800_000), left(950_000, 40_000)]
    );
}

/// An unknown service that is always open hides that the first game was left,
/// but not that the next one began, and never again after that.
#[test]
fn the_next_game_tells_which_connection_was_the_game() {
    let lobby = connection(1, 443, 0);
    let unknown = connection(2, 443, 1_000);
    let first = connection(3, 443, 100_000);
    let second = connection(4, 443, 920_000);
    let third = connection(5, 443, 1_300_000);
    let late = connection(6, 443, 1_300_000);
    let steps: &[(i64, &[Connection])] = &[
        (2_000, &[lobby, unknown]),
        (100_000, &[lobby, unknown, first]),
        (900_000, &[lobby, unknown]),
        (920_000, &[lobby, unknown, second]),
        (1_200_000, &[lobby, unknown]),
        (1_300_000, &[lobby, unknown, third]),
        (1_400_000, &[lobby, unknown]),
    ];
    assert_eq!(
        told(steps, 1_410_000),
        [
            (900_000, Change::OtherEnded(800_000)),
            (925_000, Change::NextGame(920_000)),
            (1_200_000, Change::Left(280_000)),
            (1_400_000, Change::Left(100_000)),
        ]
    );
    // Nor is it the next game when it comes much later.
    let steps: &[(i64, &[Connection])] = &[
        (100_000, &[lobby, unknown, first]),
        (900_000, &[lobby, unknown]),
        (1_300_000, &[lobby, unknown, late]),
    ];
    let hidden = (900_000, Change::OtherEnded(800_000));
    assert_eq!(told(steps, 1_400_000), [hidden]);
}

/// A service that comes and goes during a game does not end its timers.
#[test]
fn other_connections_that_end_do_not_look_like_leaving() {
    let lobby = connection(1, 443, 0);
    let game = connection(2, 443, 100_000);
    let service = connection(3, 443, 50_000);
    let back = Connection {
        local_port: 4,
        created: 260_000,
        ..service
    };
    let next = connection(5, 443, 500_000);
    let steps: &[(i64, &[Connection])] = &[
        (50_000, &[lobby, service]),
        (100_000, &[lobby, service, game]),
        (200_000, &[lobby, game]),
        (260_000, &[lobby, game, back]),
        (400_000, &[lobby, game]),
        (499_500, &[lobby, next]),
        (600_000, &[lobby]),
    ];
    assert_eq!(
        told(steps, 610_000),
        [
            (200_000, Change::OtherEnded(150_000)),
            (400_000, Change::OtherEnded(140_000)),
            (499_500, Change::Left(399_500)),
            (600_000, Change::Left(100_000)),
        ]
    );
}

/// The lobby may already be gone when the game is first seen.
#[test]
fn a_game_that_was_the_only_connection_is_left_when_it_ends() {
    let service = connection(1, 1119, 0);
    let game = connection(2, 443, 1_000);
    let steps: &[(i64, &[Connection])] = &[(10_000, &[service, game]), (50_000, &[service])];
    assert_eq!(told(steps, 60_000), [(50_000, Change::Left(49_000))]);
}

#[test]
fn addresses_cannot_be_printed() {
    let shown = format!("{:?}", connection(7, 443, 0));
    assert!(!shown.contains("203") && !shown.contains("113"), "{shown}");
}

#[test]
fn keys_have_names_and_abbreviations() {
    for text in ["Ctrl+Shift+F1", "Alt+WheelUp", "", "Num+", "Ctrl+Num+", "="] {
        assert_eq!(Shortcut::parse(text).text(), text);
    }
    let short = |text| Shortcut::parse(text).short();
    for (text, wanted) in [
        ("Middle", "MID"),
        ("WheelUp", "W↑"),
        ("WheelDown", "W↓"),
        ("X1", "M4"),
        ("F10", "F10"),
        ("Ctrl+1", "C+1"),
        ("Ctrl+Alt+Num5", "CA+N5"),
        ("PageDown", "PD"),
        ("", ""),
        ("Left", "←"),
    ] {
        assert_eq!(short(text), wanted);
    }
    let press = |code| Press { code, modifiers: 0 };
    for (code, name) in [(0x79, "F10"), (0x51, "Q"), (0xC0, "`"), (0x65, "Num5")] {
        assert!(Shortcut::parse(name).matches(press(code), false));
    }
    // Modifiers alone and the main mouse buttons are not keys.
    for name in ["Ctrl", "Shift", "Alt", "Win", "Left button", "Ctrl+", "?"] {
        let shortcut = Shortcut::parse(name);
        assert_eq!((shortcut.text(), shortcut.short()), (name, String::new()));
        assert!((0..=0x1FF).all(|code| !shortcut.matches(press(code), true)));
    }
}

const MAIN: Rect = Rect {
    left: 0,
    top: 0,
    width: 3_840,
    height: 2_018,
};
const SMALL: Rect = Rect {
    left: 0,
    top: 0,
    width: 1_920,
    height: 1_083,
};

fn panel(left: i32, top: i32, width: i32, height: i32) -> Rect {
    Rect {
        left,
        top,
        width,
        height,
    }
}

#[test]
fn the_panel_keeps_its_place_on_windows_of_any_size() {
    let small = look::scale(1_083, true, 192);
    let default = Place::default();
    assert_eq!(
        default.on(&MAIN, 184, 102, 1.0),
        panel(1_961, 1_541, 184, 102)
    );
    assert_eq!(
        default.on(&MAIN, 512, 102, 1.0).left,
        1_633,
        "right edge stays"
    );
    assert_eq!(default.on(&SMALL, 94, 51, small), panel(987, 831, 94, 51));
    let from_middle = f64::from(987 + 94 - 960) / small;
    assert!((from_middle - f64::from(1_961 + 184 - 1_920)).abs() < 1.5);

    assert_eq!(
        Place::at(&MAIN, &panel(1_961, 1_541, 184, 102), 1.0),
        default
    );
    let right = Place::at(&MAIN, &panel(3_500, 100, 184, 102), 1.0);
    assert_eq!(
        (right.right_edge, right.bottom, right.base, right.x, right.y),
        (true, false, Base::Right, 156.0, 100.0)
    );
    let left_of_middle = Place::at(&MAIN, &panel(1_500, 100, 184, 102), 1.0);
    assert_eq!(
        (
            left_of_middle.right_edge,
            left_of_middle.base,
            left_of_middle.x
        ),
        (false, Base::Center, -420.0)
    );
    assert_eq!(left_of_middle.on(&MAIN, 512, 102, 1.0).left, 1_500);
    let corner = Place::at(&SMALL, &panel(100, 50, 94, 51), small);
    assert!(!corner.right_edge && !corner.bottom);
    assert_eq!(corner.on(&SMALL, 94, 51, small), panel(100, 50, 94, 51));
    assert_eq!(corner.on(&MAIN, 184, 102, 1.0), panel(186, 93, 184, 102));
    let outside = Place {
        base: Base::Right,
        x: 9_999.0,
        y: -50.0,
        ..Place::default()
    };
    assert_eq!(outside.on(&SMALL, 94, 51, 1.0), panel(0, 1_032, 94, 51));
}

#[test]
fn a_dragged_panel_is_found_again_on_the_same_pixel() {
    let client = Rect {
        left: -1_500,
        top: 40,
        ..SMALL
    };
    let scale = look::scale(client.height, true, 96);
    for left in (0..client.width - 94).step_by(7) {
        let top = left % (client.height - 51);
        let dropped = panel(client.left + left, client.top + top, 94, 51);
        let place = Place::at(&client, &dropped, scale);
        let stored = Place::from_value(&place.to_value()).unwrap();
        assert_eq!(stored.on(&client, 94, 51, scale), dropped);
    }
}

#[test]
fn text_and_icons_shrink_with_the_window() {
    let small = look::scale(1_083, true, 192);
    let sizes = |scale: f64, alone: bool| {
        let icon = look::icon_pixels(80, scale);
        // Three digits, each half an em wide.
        let fits = |em: i32| (em + 1) / 2 * 3 <= icon - 4;
        (
            icon,
            look::timer_em(24, scale, alone, fits),
            look::text_em(24.0, scale),
            look::text_em(24.0 * look::SECOND_KEY_SIZE, scale),
        )
    };
    assert_eq!(sizes(1.0, true), (80, 24, 24, 20));
    assert_eq!(sizes(small, true), (43, 16, 13, 11));
    assert_eq!(sizes(small, false), (43, 13, 13, 11));
    assert_eq!(look::icon_pixels(40, small), 32);
    assert_eq!(look::scale(1_083, false, 192), 1.0);
    assert_eq!(look::scale(1_083, false, 96), 0.5);
    let ems = [8, 12, 16, 18, 20, 22, 24, 28, 30, 34, 36].map(|size| look::em(f64::from(size)));
    assert_eq!(ems, [13, 13, 13, 16, 20, 20, 24, 24, 29, 29, 37]);
}

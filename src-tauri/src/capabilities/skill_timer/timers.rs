//! Which timers run, for whom, and what a key press does to them. Free of
//! windows, files and sounds; times are milliseconds of one monotonic clock.

use super::keys::{Code, Press, WHEEL_DOWN, WHEEL_UP};
use super::settings::{Settings, Skill};
use std::collections::{HashMap, HashSet};

const FLASH_HALF_MS: i64 = 500;

/// All icons flash together.
pub(super) fn flash_is_on(now: i64) -> bool {
    now / FLASH_HALF_MS % 2 == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Run {
    pub end: i64,
    pub total: i64,
    /// Process of the game whose end is also the end of this timer.
    game: u32,
    warned: bool,
    /// Another account has cast the skill.
    received: bool,
}

impl Run {
    pub(super) fn left(&self, now: i64) -> i64 {
        self.end - now
    }

    pub(super) fn is_warning(&self, skill: &Skill, now: i64) -> bool {
        skill.warn > 0 && self.left(now) <= i64::from(skill.warn) * 1_000
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cleared {
    ByKey,
    ProfileSwitched,
    LeftGame,
    SharingChanged,
}

impl Cleared {
    pub(super) fn describe(self) -> &'static str {
        match self {
            Self::ByKey => "清除键",
            Self::ProfileSwitched => "切换配置",
            Self::LeftGame => "离开游戏",
            Self::SharingChanged => "切换“每个账号分开”",
        }
    }
}

/// What a key press or the passing of time has led to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Event {
    /// Catalogue number and length of the skill.
    Started {
        skill: u32,
        seconds: u32,
    },
    /// The timer has started for this many other accounts too.
    Sent {
        skill: u32,
        count: usize,
    },
    Cleared {
        count: usize,
        why: Cleared,
    },
    /// The account should use this profile from now on.
    Switched {
        account: String,
        index: usize,
    },
    /// Id of a skill that has just begun to flash.
    Warned {
        id: String,
    },
}

/// A game window and whose it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Gamer {
    pub account: String,
    pub game: u32,
}

#[derive(Default)]
struct Account {
    runs: HashMap<String, Run>,
    last: Option<Press>,
}

impl Account {
    fn has_received(&self, id: &str) -> bool {
        self.runs.get(id).is_some_and(|run| run.received)
    }
}

#[derive(Default)]
pub(super) struct Timers {
    /// Everybody's timers are under the empty name.
    accounts: HashMap<String, Account>,
    held: HashSet<Code>,
    per_account: Option<bool>,
}

impl Timers {
    fn of(&mut self, settings: &Settings, account: &str) -> &mut Account {
        let scope = settings.scope(account);
        self.accounts.entry(scope.to_string()).or_default()
    }

    pub(super) fn get(&self, settings: &Settings, account: &str, skill: &str) -> Option<Run> {
        let account = self.accounts.get(settings.scope(account))?;
        account.runs.get(skill).copied()
    }

    pub(super) fn is_running(&self) -> bool {
        self.accounts.values().any(|it| !it.runs.is_empty())
    }

    /// Processes of the games that timers run for.
    pub(super) fn games(&self) -> impl Iterator<Item = u32> + '_ {
        let runs = self.accounts.values().flat_map(|it| it.runs.values());
        runs.map(|run| run.game)
    }

    /// What other accounts have cast on this one and `shown` has no icon for.
    pub(super) fn received<'a>(
        &self,
        settings: &'a Settings,
        account: &str,
        shown: &[Skill],
    ) -> Vec<&'a Skill> {
        let Some(account) = self.accounts.get(settings.scope(account)) else {
            return Vec::new();
        };
        settings
            .skills()
            .filter(|skill| account.has_received(&skill.id))
            .filter(|skill| !shown.iter().any(|it| it.skill == skill.skill))
            .collect()
    }

    /// Whose timer the icon of one of an account's `own` skills shows: that of
    /// the same skill in another profile if another account has cast it last.
    pub(super) fn cast_as<'a>(
        &self,
        settings: &'a Settings,
        account: &str,
        own: &'a [Skill],
        skill: &'a Skill,
    ) -> &'a Skill {
        let Some(account) = self.accounts.get(settings.scope(account)) else {
            return skill;
        };
        let is_same = |it: &&Skill| it.skill == skill.skill;
        // Of several icons of one skill only the first one takes it over.
        let is_first = own.iter().find(is_same).is_some_and(|it| it.id == skill.id);
        if !is_first
            || own
                .iter()
                .any(|it| is_same(&it) && account.runs.contains_key(&it.id))
        {
            return skill;
        }
        let mut others = settings.skills().filter(is_same);
        others
            .find(|it| account.has_received(&it.id))
            .unwrap_or(skill)
    }

    #[cfg(test)]
    pub(super) fn count(&self, settings: &Settings, account: &str) -> usize {
        self.accounts
            .get(settings.scope(account))
            .map_or(0, |it| it.runs.len())
    }

    /// Whether this is a new press. Holding a key repeats it; every notch of
    /// the wheel counts.
    fn is_new(&mut self, press: Press) -> bool {
        matches!(press.code, WHEEL_UP | WHEEL_DOWN) || self.held.insert(press.code)
    }

    /// A key went down while this player's window was in front. `accepts`
    /// decides whether a skill listens to it, and `others` finds the players
    /// who see the skill's timer too.
    pub(super) fn press(
        &mut self,
        settings: &Settings,
        press: Press,
        player: &Gamer,
        accepts: impl Fn(&Skill) -> bool,
        others: impl Fn(&Skill) -> Vec<Gamer>,
        now: i64,
    ) -> Vec<Event> {
        if !self.is_new(press) {
            return Vec::new();
        }
        let account = player.account.as_str();
        let before = self.of(settings, account).last.replace(press);
        for (shortcut, step) in [(&settings.next_key, 1), (&settings.prev_key, -1)] {
            if shortcut.matches(press, false) {
                return match settings.neighbour(account, step) {
                    Some(index) => {
                        let mut events = vec![Event::Switched {
                            account: account.to_string(),
                            index,
                        }];
                        events.extend(self.clear(settings, account, Cleared::ProfileSwitched));
                        events
                    }
                    None => Vec::new(),
                };
            }
        }
        if settings.clear_key.matches(press, false) {
            let ignored = before.is_some_and(|before| {
                settings
                    .clear_ignore
                    .iter()
                    .any(|shortcut| shortcut.matches(before, false))
            });
            if !ignored {
                return Vec::from_iter(self.clear(settings, account, Cleared::ByKey));
            }
        }
        let mut events = Vec::new();
        for skill in hit(settings, press, account, accepts) {
            self.start(settings, player, skill, false, now);
            events.push(Event::Started {
                skill: skill.skill,
                seconds: skill.seconds,
            });
            events.extend(self.send(settings, player, skill, others(skill), now));
        }
        events
    }

    /// Like `press`, in a window that never shows a timer of its own: only
    /// what others see counts.
    pub(super) fn press_unseen(
        &mut self,
        settings: &Settings,
        press: Press,
        player: &Gamer,
        accepts: impl Fn(&Skill) -> bool,
        others: impl Fn(&Skill) -> Vec<Gamer>,
        now: i64,
    ) -> Vec<Event> {
        if !self.is_new(press) {
            return Vec::new();
        }
        hit(settings, press, &player.account, accepts)
            .into_iter()
            .filter_map(|skill| self.send(settings, player, skill, others(skill), now))
            .collect()
    }

    /// Starts a timer for the other players who should see it.
    fn send(
        &mut self,
        settings: &Settings,
        from: &Gamer,
        skill: &Skill,
        to: Vec<Gamer>,
        now: i64,
    ) -> Option<Event> {
        // Without separate accounts everybody sees every timer anyway.
        if !settings.per_account {
            return None;
        }
        let mut reached = HashSet::new();
        for player in to {
            if player.account != from.account && reached.insert(player.account.clone()) {
                self.start(settings, &player, skill, true, now);
            }
        }
        (!reached.is_empty()).then_some(Event::Sent {
            skill: skill.skill,
            count: reached.len(),
        })
    }

    /// Starts the timer of a skill and ends the others of its group, and that
    /// of the same skill cast by somebody else: the last cast counts.
    fn start(
        &mut self,
        settings: &Settings,
        player: &Gamer,
        skill: &Skill,
        received: bool,
        now: i64,
    ) {
        let runs = &mut self.of(settings, &player.account).runs;
        if skill.group > 0 {
            for other in settings.siblings(skill) {
                if other.id != skill.id && other.group == skill.group {
                    runs.remove(&other.id);
                }
            }
        }
        for other in settings.skills() {
            if other.id != skill.id && other.skill == skill.skill {
                let is_from_another = |run: &Run| received || run.received;
                if runs.get(&other.id).is_some_and(is_from_another) {
                    runs.remove(&other.id);
                }
            }
        }
        let total = i64::from(skill.seconds) * 1_000;
        runs.insert(
            skill.id.clone(),
            Run {
                end: now + total,
                total,
                game: player.game,
                warned: false,
                received,
            },
        );
    }

    /// Releases count wherever they happen, or a key would seem held forever.
    pub(super) fn release(&mut self, code: Code) {
        self.held.remove(&code);
    }

    pub(super) fn clear(
        &mut self,
        settings: &Settings,
        account: &str,
        why: Cleared,
    ) -> Option<Event> {
        let runs = &mut self.of(settings, account).runs;
        let before = runs.len();
        // What others have cast lasts, whichever profile is shown.
        runs.retain(|_, run| run.received && why == Cleared::ProfileSwitched);
        let count = before - runs.len();
        (count > 0).then_some(Event::Cleared { count, why })
    }

    /// The player left the game in this process. If the next one has begun
    /// already, what was cast in that one stays.
    pub(super) fn leave(
        &mut self,
        settings: &Settings,
        game: u32,
        next_began: Option<i64>,
    ) -> Option<Event> {
        if !settings.clear_on_leave {
            return None;
        }
        let mut count = 0;
        for account in self.accounts.values_mut() {
            let before = account.runs.len();
            account.runs.retain(|_, run| {
                let is_new = next_began.is_some_and(|began| run.end - run.total >= began);
                run.game != game || is_new
            });
            count += before - account.runs.len();
        }
        (count > 0).then_some(Event::Cleared {
            count,
            why: Cleared::LeftGame,
        })
    }

    /// Ends what is over and reports what has begun to flash, for every
    /// account, shown or not.
    pub(super) fn tick(&mut self, settings: &Settings, now: i64) -> Vec<Event> {
        let mut events = Vec::new();
        for account in self.accounts.values_mut() {
            account.runs.retain(|_, run| run.end > now);
            if account.runs.is_empty() {
                continue;
            }
            for skill in settings.skills() {
                let Some(run) = account.runs.get_mut(&skill.id) else {
                    continue;
                };
                if !run.warned && run.is_warning(skill, now) {
                    run.warned = true;
                    let warned = Event::Warned {
                        id: skill.id.clone(),
                    };
                    // One cast that several accounts see sounds once.
                    if !events.contains(&warned) {
                        events.push(warned);
                    }
                }
            }
        }
        events
    }

    /// After a change of settings: running timers go on, with their new
    /// length; only skills that are gone lose theirs.
    pub(super) fn follow(&mut self, settings: &Settings) -> Option<Event> {
        let mut cleared = None;
        if self
            .per_account
            .replace(settings.per_account)
            .is_some_and(|before| before != settings.per_account)
        {
            let count: usize = self.accounts.values().map(|it| it.runs.len()).sum();
            self.accounts.clear();
            cleared = (count > 0).then_some(Event::Cleared {
                count,
                why: Cleared::SharingChanged,
            });
        }
        for (name, account) in &mut self.accounts {
            let profile = settings.profile_for(name);
            account.runs.retain(|id, run| {
                let skill = if run.received {
                    let sent = |skill: &&Skill| skill.id == *id && skill.is_sent_to(name);
                    settings.skills().find(sent)
                } else {
                    profile.and_then(|it| it.skills.iter().find(|skill| skill.id == *id))
                };
                let Some(skill) = skill else {
                    return false;
                };
                let total = i64::from(skill.seconds) * 1_000;
                run.end += total - run.total;
                run.total = total;
                true
            });
        }
        cleared
    }

    /// The skill for the middle of the screen: flashing, and the first to end.
    pub(super) fn center<'a>(
        &self,
        settings: &Settings,
        account: &str,
        skills: impl IntoIterator<Item = &'a Skill>,
        now: i64,
    ) -> Option<(&'a Skill, Run)> {
        skills
            .into_iter()
            .filter(|skill| skill.center)
            .filter_map(|skill| Some((skill, self.get(settings, account, &skill.id)?)))
            .filter(|(skill, run)| run.is_warning(skill, now))
            .min_by_key(|(_, run)| run.end)
    }
}

/// The skills of an account's profile that a key press starts.
fn hit<'a>(
    settings: &'a Settings,
    press: Press,
    account: &str,
    accepts: impl Fn(&Skill) -> bool,
) -> Vec<&'a Skill> {
    let Some(profile) = settings.profile_for(account) else {
        return Vec::new();
    };
    let loose = settings.loose_modifiers;
    let is_hit = |skill: &&Skill| {
        let keys = [&skill.key, &skill.key2];
        keys.iter().any(|key| key.matches(press, loose)) && accepts(skill)
    };
    profile.skills.iter().filter(is_hit).collect()
}

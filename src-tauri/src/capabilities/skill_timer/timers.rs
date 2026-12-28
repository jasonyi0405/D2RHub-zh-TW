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
    /// Process of the game window the key was pressed in.
    game: u32,
    warned: bool,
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

#[derive(Default)]
struct Account {
    runs: HashMap<String, Run>,
    last: Option<Press>,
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

    #[cfg(test)]
    pub(super) fn count(&self, settings: &Settings, account: &str) -> usize {
        self.accounts
            .get(settings.scope(account))
            .map_or(0, |it| it.runs.len())
    }

    /// A key went down while this account's game window was in front.
    /// `accepts` decides whether a skill listens to this window.
    pub(super) fn press(
        &mut self,
        settings: &Settings,
        press: Press,
        game: u32,
        account: &str,
        accepts: impl Fn(&Skill) -> bool,
        now: i64,
    ) -> Vec<Event> {
        let wheel = matches!(press.code, WHEEL_UP | WHEEL_DOWN);
        // Holding a key repeats it; every notch of the wheel counts.
        if !wheel && !self.held.insert(press.code) {
            return Vec::new();
        }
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
        let Some(profile) = settings.profile_for(account) else {
            return Vec::new();
        };
        let loose = settings.loose_modifiers;
        let mut events = Vec::new();
        for skill in &profile.skills {
            let hit = [&skill.key, &skill.key2]
                .iter()
                .any(|shortcut| shortcut.matches(press, loose));
            if !hit || !accepts(skill) {
                continue;
            }
            let runs = &mut self.of(settings, account).runs;
            if skill.group > 0 {
                for other in &profile.skills {
                    if other.id != skill.id && other.group == skill.group {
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
                    game,
                    warned: false,
                },
            );
            events.push(Event::Started {
                skill: skill.skill,
                seconds: skill.seconds,
            });
        }
        events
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
        let count = runs.len();
        runs.clear();
        (count > 0).then_some(Event::Cleared { count, why })
    }

    /// The player left the game in this process.
    pub(super) fn leave(&mut self, settings: &Settings, game: u32) -> Option<Event> {
        if !settings.clear_on_leave {
            return None;
        }
        let mut count = 0;
        for account in self.accounts.values_mut() {
            let before = account.runs.len();
            account.runs.retain(|_, run| run.game != game);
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
        for (name, account) in &mut self.accounts {
            account.runs.retain(|_, run| run.end > now);
            if account.runs.is_empty() {
                continue;
            }
            let Some(profile) = settings.profile_for(name) else {
                continue;
            };
            for skill in &profile.skills {
                let Some(run) = account.runs.get_mut(&skill.id) else {
                    continue;
                };
                if !run.warned && run.is_warning(skill, now) {
                    run.warned = true;
                    events.push(Event::Warned {
                        id: skill.id.clone(),
                    });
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
                let Some(skill) =
                    profile.and_then(|it| it.skills.iter().find(|skill| skill.id == *id))
                else {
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
        settings: &'a Settings,
        account: &str,
        skills: &'a [Skill],
        now: i64,
    ) -> Option<(&'a Skill, Run)> {
        skills
            .iter()
            .filter(|skill| skill.center)
            .filter_map(|skill| Some((skill, self.get(settings, account, &skill.id)?)))
            .filter(|(skill, run)| run.is_warning(skill, now))
            .min_by_key(|(_, run)| run.end)
    }
}

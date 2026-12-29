//! Preferences of the skill timers and the file they live in.
//!
//! The file has the plain shape its description promises: one JSON object
//! without an envelope. Every part keeps fields it does not know, a value that
//! makes no sense falls back to its default, and a file that cannot be read is
//! put aside instead of being overwritten.

use super::catalog;
use super::keys::Shortcut;
use super::place::Place;
use crate::infrastructure::durable_fs;
use parking_lot::Mutex;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const VERSION: u32 = 1;
/// Far more than anybody sets up; keeps a damaged file from filling memory.
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
pub(super) const OWN_SOUND: u32 = 99;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Effect {
    Radial,
    Bar,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Corner {
    Tl,
    Tr,
    Bl,
    Br,
}

impl Corner {
    pub(super) fn is_top(self) -> bool {
        matches!(self, Self::Tl | Self::Tr)
    }

    pub(super) fn is_right(self) -> bool {
        matches!(self, Self::Tr | Self::Br)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum PositionBy {
    #[default]
    Shared,
    Profile,
    Account,
}

/// Declares a group of settings: its fields with their defaults and what they
/// accept. Reading is forgiving, writing keeps unknown fields.
macro_rules! group {
    ($(#[$meta:meta])* $name:ident {
        $($(#[$note:meta])* $field:ident : $kind:ty = $default:expr, $valid:expr;)*
    }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq)]
        pub(super) struct $name {
            $($(#[$note])* pub $field: $kind,)*
            pub extra: Map<String, Value>,
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default,)* extra: Map::new() }
            }
        }

        impl $name {
            /// Takes over the fields that make sense and names the others.
            fn overlay(&mut self, fields: &Map<String, Value>, mut invalid: impl FnMut(&str)) {
                for (name, value) in fields {
                    match name.as_str() {
                        $(stringify!($field) => match parse::<$kind>(value).filter($valid) {
                            Some(value) => self.$field = value,
                            None => invalid(name),
                        },)*
                        _ => {
                            self.extra.insert(name.clone(), value.clone());
                        }
                    }
                }
            }

            fn fields(&self) -> Map<String, Value> {
                let mut fields = self.extra.clone();
                $(fields.insert(
                    stringify!($field).to_string(),
                    serde_json::to_value(&self.$field).unwrap_or(Value::Null),
                );)*
                fields
            }
        }
    };
}

fn parse<T: DeserializeOwned>(value: &Value) -> Option<T> {
    serde_json::from_value(value.clone()).ok()
}

fn any<T>(_: &T) -> bool {
    true
}

group! {
    /// How the icons look.
    Look {
        icon: u32 = 80, |size| (40..=140).contains(size) && size % 10 == 0;
        effect: Effect = Effect::Radial, any;
        show_timer: bool = true, any;
        timer_font: u32 = 24, |size| (8..=36).contains(size);
        timer_pos: Corner = Corner::Br, any;
        minutes: bool = false, any;
        show_key: bool = false, any;
        key_font: u32 = 24, |size| (8..=36).contains(size);
        key_pos: Corner = Corner::Tl, any;
        show_name: bool = false, any;
        background: u32 = 0, |percent| *percent <= 100;
    }
}

group! {
    /// One skill of a profile.
    SkillFields {
        id: String = String::new(), any;
        skill: u32 = 0, any;
        key: Shortcut = Shortcut::default(), any;
        key2: Shortcut = Shortcut::default(), any;
        window: String = String::new(), any;
        /// Accounts, or `main`, whose panel shows the timer too.
        also: Vec<String> = Vec::new(), any;
        group: u32 = 0, |group| *group <= 5;
        seconds: u32 = 60, |seconds| (1..=9_999).contains(seconds);
        warn: u32 = 10, |seconds| *seconds <= 9_999;
        sound: u32 = 0, any;
        sound_file: String = String::new(), any;
        volume: u32 = 20, |percent| *percent <= 100;
        center: bool = false, any;
    }
}
pub(super) type Skill = SkillFields;

impl Skill {
    /// The main account may be any of them.
    pub(super) fn is_sent_to(&self, account: &str) -> bool {
        self.also
            .iter()
            .any(|it| it == account || it == super::MAIN_ACCOUNT)
    }
}

group! {
    ProfileFields {
        id: String = String::new(), any;
        name: String = String::new(), any;
        class: String = "sor".to_string(), any;
        per_row: u32 = 10, |count| (1..=30).contains(count);
        accounts: Vec<String> = Vec::new(), any;
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Profile {
    pub fields: ProfileFields,
    /// Only used while every profile has its own position.
    pub position: Option<Place>,
    pub skills: Vec<Skill>,
}

impl std::ops::Deref for Profile {
    type Target = ProfileFields;
    fn deref(&self) -> &ProfileFields {
        &self.fields
    }
}

impl Profile {
    fn from_value(value: &Value) -> Option<Self> {
        let mut fields = value.as_object()?.clone();
        let position = fields
            .remove("position")
            .as_ref()
            .and_then(Place::from_value);
        let skills = match fields.remove("skills") {
            Some(Value::Array(skills)) => skills
                .iter()
                .filter_map(Value::as_object)
                .map(|fields| {
                    let mut skill = Skill::default();
                    if let Some(known) = fields
                        .get("skill")
                        .and_then(Value::as_u64)
                        .and_then(|id| catalog::skill(id as u32))
                    {
                        skill.seconds = known.seconds;
                    }
                    skill.overlay(fields, |_| {});
                    skill
                })
                .collect(),
            _ => Vec::new(),
        };
        let mut profile = Self {
            position,
            skills,
            ..Self::default()
        };
        profile.fields.overlay(&fields, |_| {});
        Some(profile)
    }

    fn to_value(&self) -> Value {
        let mut fields = self.fields.fields();
        fields.insert(
            "position".to_string(),
            self.position.as_ref().map_or(Value::Null, Place::to_value),
        );
        let skills = self
            .skills
            .iter()
            .map(|skill| Value::Object(skill.fields()));
        fields.insert("skills".to_string(), skills.collect());
        Value::Object(fields)
    }

    pub(super) fn accepts(&self, account: &str) -> bool {
        self.accounts.is_empty() || self.accounts.iter().any(|known| known == account)
    }
}

group! {
    General {
        version: u32 = VERSION, any;
        enabled: bool = false, any;
        /// The profile of every window that has none of its own.
        active: usize = 0, any;
        next_key: Shortcut = Shortcut::parse("PageDown"), any;
        prev_key: Shortcut = Shortcut::parse("PageUp"), any;
        clear_key: Shortcut = Shortcut::default(), any;
        clear_ignore: Vec<Shortcut> = Vec::new(), any;
        clear_on_leave: bool = true, any;
        loose_modifiers: bool = false, any;
        follow_scale: bool = true, any;
        per_account: bool = true, any;
        account_profiles: BTreeMap<String, String> = BTreeMap::new(), any;
        position_by: PositionBy = PositionBy::Shared, any;
        target_window: String = String::new(), any;
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Settings {
    pub general: General,
    pub look: Look,
    pub position: Place,
    pub account_positions: BTreeMap<String, Place>,
    pub profiles: Vec<Profile>,
}

impl std::ops::Deref for Settings {
    type Target = General;
    fn deref(&self) -> &General {
        &self.general
    }
}

impl Settings {
    pub(super) fn from_value(value: &Value) -> Self {
        let mut settings = Self::default();
        let Some(fields) = value.as_object() else {
            return settings;
        };
        let mut fields = fields.clone();
        if let Some(Value::Object(look)) = fields.remove("look") {
            settings.look.overlay(&look, |_| {});
        }
        if let Some(place) = fields
            .remove("position")
            .as_ref()
            .and_then(Place::from_value)
        {
            settings.position = place;
        }
        if let Some(Value::Object(places)) = fields.remove("account_positions") {
            settings.account_positions = places
                .iter()
                .filter_map(|(account, place)| Some((account.clone(), Place::from_value(place)?)))
                .collect();
        }
        if let Some(Value::Array(profiles)) = fields.remove("profiles") {
            settings.profiles = profiles.iter().filter_map(Profile::from_value).collect();
        }
        settings.general.overlay(&fields, |_| {});
        settings.complete();
        settings
    }

    pub(super) fn to_value(&self) -> Value {
        let mut fields = self.general.fields();
        let places = self
            .account_positions
            .iter()
            .map(|(account, place)| (account.clone(), place.to_value()));
        for (name, value) in [
            ("look", Value::Object(self.look.fields())),
            ("position", self.position.to_value()),
            ("account_positions", Value::Object(places.collect())),
            (
                "profiles",
                self.profiles.iter().map(Profile::to_value).collect(),
            ),
        ] {
            fields.insert(name.to_string(), value);
        }
        Value::Object(fields)
    }

    /// Timers and choices refer to ids, so each has to exist exactly once.
    fn complete(&mut self) {
        let mut seen = HashSet::new();
        let mut unique = |id: &mut String| {
            while id.is_empty() || !seen.insert(id.clone()) {
                *id = uuid::Uuid::new_v4().simple().to_string();
            }
        };
        for profile in &mut self.profiles {
            unique(&mut profile.fields.id);
        }
        for skill in self
            .profiles
            .iter_mut()
            .flat_map(|profile| &mut profile.skills)
        {
            unique(&mut skill.id);
        }
        let last = self.profiles.len().saturating_sub(1);
        self.general.active = self.general.active.min(last);
    }

    /// Takes over what the settings page sends. Positions and choices of
    /// profiles have their own ways in, so a page that is a moment behind
    /// cannot undo what was just done in the game.
    fn change(&mut self, changes: &Map<String, Value>) -> Result<(), String> {
        let mut general = changes.clone();
        for own in [
            "position",
            "account_positions",
            "account_profiles",
            "active",
            "version",
        ] {
            general.remove(own);
        }
        let mut invalid = None;
        if let Some(look) = general.remove("look") {
            let look = look.as_object().ok_or("技能倒计时设置的值无效：look")?;
            self.look
                .overlay(look, |name| invalid = Some(name.to_string()));
        }
        if let Some(profiles) = general.remove("profiles") {
            let profiles = profiles
                .as_array()
                .ok_or("技能倒计时设置的值无效：profiles")?;
            let shared = self.profiles.get(self.active).map(|it| it.id.clone());
            let mut next: Vec<Profile> = profiles.iter().filter_map(Profile::from_value).collect();
            for profile in &mut next {
                let known = self.profiles.iter().find(|it| it.id == profile.id);
                profile.position = known.and_then(|known| known.position.clone());
            }
            self.profiles = next;
            // Stays on the same profile when others were added or removed.
            if let Some(index) =
                shared.and_then(|id| self.profiles.iter().position(|profile| profile.id == id))
            {
                self.general.active = index;
            }
        }
        self.general
            .overlay(&general, |name| invalid = Some(name.to_string()));
        if let Some(name) = invalid {
            return Err(format!("技能倒计时设置的值无效：{name}"));
        }
        self.complete();
        Ok(())
    }

    /// Whose choices and timers a window uses: an empty text is everybody's.
    pub(super) fn scope<'a>(&self, account: &'a str) -> &'a str {
        if self.per_account {
            account
        } else {
            ""
        }
    }

    pub(super) fn can_use(&self, index: usize, account: &str) -> bool {
        let scope = self.scope(account);
        scope.is_empty() || self.profiles[index].accepts(scope)
    }

    /// The chosen profile, else the shared one, else the first that fits.
    pub(super) fn index_for(&self, account: &str) -> Option<usize> {
        if self.profiles.is_empty() {
            return None;
        }
        let scope = self.scope(account);
        if let Some(id) = self
            .account_profiles
            .get(scope)
            .filter(|_| !scope.is_empty())
        {
            let chosen = self.profiles.iter().position(|profile| profile.id == *id);
            if let Some(index) = chosen.filter(|index| self.can_use(*index, account)) {
                return Some(index);
            }
        }
        let shared = self.active.min(self.profiles.len() - 1);
        if self.can_use(shared, account) {
            return Some(shared);
        }
        (0..self.profiles.len()).find(|index| self.can_use(*index, account))
    }

    pub(super) fn profile_for(&self, account: &str) -> Option<&Profile> {
        self.index_for(account).map(|index| &self.profiles[index])
    }

    pub(super) fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    /// The skills of all profiles, in their order.
    pub(super) fn skills(&self) -> impl Iterator<Item = &Skill> {
        self.profiles.iter().flat_map(|profile| &profile.skills)
    }

    /// All skills of the profile this one is in.
    pub(super) fn siblings(&self, skill: &Skill) -> &[Skill] {
        self.profiles
            .iter()
            .find(|profile| profile.skills.iter().any(|it| it.id == skill.id))
            .map_or(&[], |profile| &profile.skills)
    }

    /// The next or the previous profile this account can use, round and round.
    pub(super) fn neighbour(&self, account: &str, step: isize) -> Option<usize> {
        let usable: Vec<usize> = (0..self.profiles.len())
            .filter(|index| self.can_use(*index, account))
            .collect();
        if usable.len() < 2 {
            return None;
        }
        let current = self.index_for(account)?;
        let at = usable.iter().position(|index| *index == current)? as isize;
        Some(usable[(at + step).rem_euclid(usable.len() as isize) as usize])
    }

    pub(super) fn choose(&mut self, account: &str, index: usize) {
        let scope = self.scope(account).to_string();
        if scope.is_empty() {
            self.general.active = index;
        } else {
            let id = self.profiles[index].id.clone();
            self.general.account_profiles.insert(scope, id);
        }
    }

    /// The place of the panel, or `None` while it still has to be copied from
    /// the shared one. Without a profile the shared one is meant.
    pub(super) fn own_place(&self, account: &str, profile: &str) -> Option<&Place> {
        match self.position_by {
            PositionBy::Profile if !profile.is_empty() => self.profile(profile)?.position.as_ref(),
            PositionBy::Account if !account.is_empty() => self.account_positions.get(account),
            _ => Some(&self.position),
        }
    }

    pub(super) fn place(&self, account: &str, profile: &str) -> &Place {
        self.own_place(account, profile).unwrap_or(&self.position)
    }

    pub(super) fn set_place(&mut self, account: &str, profile: &str, place: Place) {
        match self.position_by {
            PositionBy::Profile if !profile.is_empty() => {
                if let Some(profile) = self
                    .profiles
                    .iter_mut()
                    .find(|known| known.fields.id == profile)
                {
                    profile.position = Some(place);
                }
            }
            PositionBy::Account if !account.is_empty() => {
                self.account_positions.insert(account.to_string(), place);
            }
            _ => self.position = place,
        }
    }
}

struct Loaded {
    settings: Arc<Settings>,
    /// Changes when a position is replaced from outside the panel's thread.
    placement_revision: u64,
}

pub(super) struct Store {
    path: PathBuf,
    loaded: Mutex<Loaded>,
    /// What the file holds. Its lock is held while writing, so that nobody
    /// has to wait for the disk to read the settings.
    saved: Mutex<Arc<Settings>>,
}

impl Store {
    pub(super) fn open(app_data: &Path) -> Self {
        let path = app_data
            .join("modules")
            .join("skill-timer")
            .join("config.json");
        let settings = match read(&path) {
            Ok(Some(value)) => Settings::from_value(&value),
            Ok(None) => Settings::default(),
            Err(reason) => {
                super::log("WARN", &format!("设置读取失败，改用默认值：{reason}"));
                put_aside(&path);
                Settings::default()
            }
        };
        let settings = Arc::new(settings);
        Self {
            path,
            loaded: Mutex::new(Loaded {
                settings: settings.clone(),
                placement_revision: 0,
            }),
            saved: Mutex::new(settings),
        }
    }

    pub(super) fn settings(&self) -> Arc<Settings> {
        self.loaded.lock().settings.clone()
    }

    pub(super) fn placement(&self) -> (Arc<Settings>, u64) {
        let loaded = self.loaded.lock();
        (loaded.settings.clone(), loaded.placement_revision)
    }

    /// Takes over changes from the settings page; `save` has to follow.
    pub(super) fn change(&self, changes: &Map<String, Value>) -> Result<(), String> {
        let mut loaded = self.loaded.lock();
        let mut next = Settings::clone(&loaded.settings);
        next.change(changes)?;
        loaded.replace(next);
        Ok(())
    }

    /// Takes effect at once; `save` has to follow.
    pub(super) fn change_in_memory(&self, act: impl FnOnce(&mut Settings)) {
        let mut loaded = self.loaded.lock();
        let mut next = Settings::clone(&loaded.settings);
        act(&mut next);
        loaded.replace(next);
    }

    /// Moves the panel from outside, even while it is being dragged.
    pub(super) fn replace_place(&self, act: impl FnOnce(&mut Settings)) {
        self.loaded.lock().placement_revision += 1;
        self.change_in_memory(act);
    }

    /// Keeps where a drag ended, unless the position was replaced meanwhile.
    pub(super) fn pin(&self, revision: u64, act: impl FnOnce(&mut Settings)) -> bool {
        let mut loaded = self.loaded.lock();
        if loaded.placement_revision != revision {
            return false;
        }
        let mut next = Settings::clone(&loaded.settings);
        act(&mut next);
        loaded.replace(next);
        true
    }

    /// Writes the settings if they changed. When that fails they still hold
    /// until D2RHub ends, and the next change tries again.
    pub(super) fn save(&self) -> Result<(), String> {
        let mut saved = self.saved.lock();
        let settings = self.settings();
        if Arc::ptr_eq(&saved, &settings) {
            return Ok(());
        }
        write(&self.path, &settings.to_value())
            .map_err(|error| format!("保存技能倒计时设置失败：{error}"))?;
        *saved = settings;
        Ok(())
    }
}

impl Loaded {
    fn replace(&mut self, next: Settings) {
        if *self.settings != next {
            self.settings = Arc::new(next);
        }
    }
}

fn read(path: &Path) -> Result<Option<Value>, String> {
    let length = match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => metadata.len(),
        Ok(_) => return Err("不是文件".to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.kind().to_string()),
    };
    if length > MAX_FILE_BYTES {
        return Err("文件过大".to_string());
    }
    let bytes = std::fs::read(path).map_err(|error| error.kind().to_string())?;
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let value: Value =
        serde_json::from_slice(text).map_err(|error| format!("第 {} 行格式错误", error.line()))?;
    if value.is_object() {
        Ok(Some(value))
    } else {
        Err("内容不是设置".to_string())
    }
}

fn put_aside(path: &Path) {
    if !path.is_file() {
        return;
    }
    let tag = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let kept = (0..100)
        .map(|count| path.with_file_name(format!("config.damaged-{tag}-{count}.json")))
        .find(|kept| !kept.exists());
    if let Some(kept) = kept {
        if let Err(error) = std::fs::rename(path, kept) {
            super::log("WARN", &format!("无法移开损坏的设置文件：{}", error.kind()));
        }
    }
}

fn write(path: &Path, value: &Value) -> Result<(), String> {
    let folder = path.parent().ok_or("没有文件夹")?;
    std::fs::create_dir_all(folder).map_err(|error| error.kind().to_string())?;
    let bytes = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    let staged = path.with_file_name(format!(".config-{}.tmp", uuid::Uuid::new_v4().simple()));
    let written = (|| {
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&staged)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        if path.exists() {
            durable_fs::durable_sibling_replace(&staged, path)
        } else {
            durable_fs::durable_sibling_rename(&staged, path)
        }
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    written.map_err(|error| error.kind().to_string())
}

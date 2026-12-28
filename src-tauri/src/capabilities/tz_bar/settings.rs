//! Preferences of the Terror Zone bar, in a file of their own.

use super::style;
use super::zones::{self, DEFAULT_FAVORITES};
use crate::capabilities::game_overlay::geometry::{inside, Rect};
use crate::capabilities::game_overlay::paint::Rgb;
use crate::capabilities::game_overlay::sidecar::Sidecar;
use crate::infrastructure::module_config::ModuleConfigError;
use parking_lot::Mutex;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use std::path::Path;
use std::sync::Arc;

const MODULE_ID: &str = "tz-bar";
const SCHEMA_VERSION: u32 = 1;
/// The API Token or custom address, encrypted for this Windows user.
const TOKEN_FIELD: &str = "token_protected";
const MAX_TOKEN_LENGTH: usize = 4_096;

/// One unit is the game's client height divided by this value.
pub(crate) const UNITS_PER_HEIGHT: f64 = 2160.0;
const MAX_OFFSET_X: f64 = 20_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Remaining,
    Current,
    Next,
}

/// Stored as the initials of the groups from left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Order([Group; 3]);

impl Order {
    const CODES: [(&'static str, [Group; 3]); 6] = {
        use Group::{Current, Next, Remaining};
        [
            ("rcn", [Remaining, Current, Next]),
            ("rnc", [Remaining, Next, Current]),
            ("crn", [Current, Remaining, Next]),
            ("cnr", [Current, Next, Remaining]),
            ("ncr", [Next, Current, Remaining]),
            ("nrc", [Next, Remaining, Current]),
        ]
    };

    pub(crate) fn groups(self) -> [Group; 3] {
        self.0
    }

    pub(crate) fn from_code(code: &str) -> Option<Self> {
        Self::CODES
            .iter()
            .find(|(known, _)| *known == code)
            .map(|(_, groups)| Self(*groups))
    }

    fn code(self) -> &'static str {
        Self::CODES
            .iter()
            .find(|(_, groups)| *groups == self.0)
            .map_or("rcn", |(code, _)| code)
    }
}

impl Serialize for Order {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

impl<'de> Deserialize<'de> for Order {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let code = String::deserialize(deserializer)?;
        Self::from_code(&code).ok_or_else(|| serde::de::Error::custom("unknown order"))
    }
}

/// Stored as `#RRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Color(pub Rgb);

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let [red, green, blue] = self.0;
        serializer.serialize_str(&format!("#{red:02X}{green:02X}{blue:02X}"))
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.strip_prefix('#')
            .filter(|digits| digits.len() == 6 && digits.bytes().all(|it| it.is_ascii_hexdigit()))
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(|value| Self([(value >> 16) as u8, (value >> 8) as u8, value as u8]))
            .ok_or_else(|| serde::de::Error::custom("not a color"))
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Layout {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ProgressPlace {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SourceChoice {
    /// By the interface language.
    Auto,
    Cn,
    International,
}

/// Where the bar is pinned. The anchor is the third of the game window that
/// holds its centre: 0 keeps the left edge, 0.5 the centre, 1 the right edge.
/// `offset_x` is the distance from there, to the left for the right edge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Position {
    pub anchor: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

impl Default for Position {
    fn default() -> Self {
        Self {
            anchor: 1.0,
            offset_x: 311.5,
            offset_y: 6.4,
        }
    }
}

impl Position {
    fn from_value(value: &Value) -> Option<Self> {
        let number = |key: &str| value.get(key)?.as_f64().filter(|value| value.is_finite());
        let position = Self {
            anchor: number("anchor")?,
            offset_x: number("offset_x")?,
            offset_y: number("offset_y")?,
        };
        let sane = [0.0, 0.5, 1.0].contains(&position.anchor)
            && position.offset_x.abs() < MAX_OFFSET_X
            && (0.0..MAX_OFFSET_X).contains(&position.offset_y);
        sane.then_some(position)
    }

    /// Where a bar of this size goes. It never leaves the game window.
    pub(crate) fn place(&self, client: &Rect, width: i32, height: i32, scale: f64) -> Rect {
        let offset = (self.offset_x * scale).round() as i32;
        let left = if self.anchor >= 1.0 {
            client.width - offset - width
        } else if self.anchor > 0.0 {
            let middle = f64::from(client.width) / 2.0 + self.offset_x * scale;
            (middle - f64::from(width) / 2.0).round() as i32
        } else {
            offset
        };
        let top = (self.offset_y * scale).round() as i32;
        Rect {
            left: client.left + inside(left, client.width - width),
            top: client.top + inside(top, client.height - height),
            width,
            height,
        }
    }

    /// The position that puts a bar of this size at a screen point.
    pub(crate) fn at(
        client: &Rect,
        (left, top): (i32, i32),
        width: i32,
        height: i32,
        scale: f64,
    ) -> Self {
        let left = f64::from(inside(left - client.left, client.width - width));
        let top = f64::from(inside(top - client.top, client.height - height));
        let (room, width) = (f64::from(client.width), f64::from(width));
        let middle = (left + width / 2.0) / room;
        let (anchor, offset) = if middle < 1.0 / 3.0 {
            (0.0, left)
        } else if middle > 2.0 / 3.0 {
            (1.0, room - left - width)
        } else {
            (0.5, left + width / 2.0 - room / 2.0)
        };
        Self {
            anchor,
            offset_x: offset / scale,
            offset_y: top / scale,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct TzBarSettings {
    pub enabled: bool,
    pub show_current: bool,
    pub layout: Layout,
    pub order: Order,
    pub font_size: u32,
    pub follow_window_size: bool,
    pub bold: bool,
    pub current_color: Color,
    pub next_color: Color,
    pub time_color: Color,
    pub show_progress: bool,
    pub progress_place: ProgressPlace,
    /// Empty for the calibrated system fonts.
    pub font_family: String,
    pub background_opacity: u32,
    /// Title of the only game window to appear on; empty for all of them.
    pub target_window: String,
    pub position: Position,
    pub favorites: Vec<String>,
    pub remind_favorites: bool,
    pub speak_favorites: bool,
    pub voice_volume: u32,
    pub source: SourceChoice,
}

impl Default for TzBarSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            show_current: true,
            layout: Layout::Horizontal,
            order: Order([Group::Remaining, Group::Current, Group::Next]),
            font_size: 32,
            follow_window_size: true,
            bold: true,
            current_color: Color(style::CURRENT),
            next_color: Color(style::NEXT),
            time_color: Color(style::TIME),
            show_progress: true,
            progress_place: ProgressPlace::Bottom,
            font_family: String::new(),
            background_opacity: 0,
            target_window: String::new(),
            position: Position::default(),
            favorites: DEFAULT_FAVORITES.map(str::to_string).to_vec(),
            remind_favorites: true,
            speak_favorites: false,
            voice_volume: 70,
            source: SourceChoice::Auto,
        }
    }
}

/// Reads one field on its own: `None` when it is missing or makes no sense.
fn field<T: for<'de> Deserialize<'de>>(
    payload: &Map<String, Value>,
    name: &str,
    valid: impl Fn(&T) -> bool,
) -> Option<T> {
    T::deserialize(payload.get(name)?).ok().filter(valid)
}

impl TzBarSettings {
    /// Takes over what is present and valid; `rejected` receives the names of
    /// the fields that are present but are not.
    fn overlay(&mut self, payload: &Map<String, Value>, mut rejected: impl FnMut(&'static str)) {
        macro_rules! take {
            ($name:ident, $valid:expr) => {
                match field(payload, stringify!($name), $valid) {
                    Some(value) => self.$name = value,
                    None if payload.contains_key(stringify!($name)) => rejected(stringify!($name)),
                    None => {}
                }
            };
            ($name:ident) => {
                take!($name, |_| true)
            };
        }
        let percent = |value: &u32| *value <= 100;
        let short = |text: &String| text.chars().count() <= 512;
        take!(enabled);
        take!(show_current);
        take!(layout);
        take!(order);
        take!(font_size, |size: &u32| style::SIZES
            .iter()
            .any(|known| known.setting == *size));
        take!(follow_window_size);
        take!(bold);
        take!(current_color);
        take!(next_color);
        take!(time_color);
        take!(show_progress);
        take!(progress_place);
        take!(font_family, short);
        take!(background_opacity, percent);
        take!(target_window, short);
        take!(remind_favorites);
        take!(speak_favorites);
        take!(voice_volume, percent);
        take!(source);
        match field(payload, "favorites", |_: &Vec<String>| true) {
            Some(codes) => {
                self.favorites = codes
                    .iter()
                    .map(|code| zones::normalize_code(code))
                    .filter(|code| zones::is_known_code(code))
                    .collect();
            }
            None if payload.contains_key("favorites") => rejected("favorites"),
            None => {}
        }
        match payload.get("position").map(Position::from_value) {
            Some(Some(position)) => self.position = position,
            Some(None) => rejected("position"),
            None => {}
        }
    }

    fn from_payload(payload: &Map<String, Value>) -> Self {
        let mut settings = Self::default();
        settings.overlay(payload, |name| {
            super::log("WARN", &format!("设置 {name} 的值无效，改用默认值"));
        });
        settings
    }

    fn fields(&self) -> Result<Map<String, Value>, String> {
        match serde_json::to_value(self).map_err(|error| error.to_string())? {
            Value::Object(fields) => Ok(fields),
            _ => Ok(Map::new()),
        }
    }
}

/// What the user typed into the API Token field.
#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) enum Entry {
    /// Use the public copy.
    #[default]
    Empty,
    Token(String),
    /// An address of the user's own, asked without a Token.
    Url(String),
}

/// Never shows the Token, so it cannot reach a log by accident.
impl std::fmt::Debug for Entry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "Empty",
            Self::Token(_) => "Token(…)",
            Self::Url(_) => "Url(…)",
        })
    }
}

impl Entry {
    pub(crate) fn parse(text: &str) -> Self {
        let text = text.trim();
        if text.is_empty() {
            Self::Empty
        } else if text
            .get(..8)
            .is_some_and(|start| start.eq_ignore_ascii_case("https://"))
        {
            Self::Url(text.to_string())
        } else {
            Self::Token(text.to_string())
        }
    }
}

struct Loaded {
    settings: Arc<TzBarSettings>,
    token: String,
    token_revision: u64,
    /// Changes when the position is replaced from outside the bar's thread.
    placement_revision: u64,
    sidecar: Sidecar,
}

pub(crate) struct Store {
    loaded: Mutex<Loaded>,
}

impl Store {
    pub(crate) fn open(app_data: &Path) -> Result<Self, ModuleConfigError> {
        let sidecar = Sidecar::open(app_data, MODULE_ID, SCHEMA_VERSION, |message| {
            super::log("WARN", message);
        })?;
        Ok(Self {
            loaded: Mutex::new(Loaded {
                settings: Arc::new(TzBarSettings::from_payload(sidecar.payload())),
                token: read_token(sidecar.payload()),
                token_revision: 1,
                placement_revision: 0,
                sidecar,
            }),
        })
    }

    pub(crate) fn settings(&self) -> Arc<TzBarSettings> {
        self.loaded.lock().settings.clone()
    }

    pub(crate) fn placement(&self) -> (Arc<TzBarSettings>, u64) {
        let loaded = self.loaded.lock();
        (loaded.settings.clone(), loaded.placement_revision)
    }

    pub(crate) fn token(&self) -> String {
        self.loaded.lock().token.clone()
    }

    pub(crate) fn entry(&self) -> (Entry, u64) {
        let loaded = self.loaded.lock();
        (Entry::parse(&loaded.token), loaded.token_revision)
    }

    /// Changes some preferences. The position only moves by dragging the bar
    /// or by resetting it.
    pub(crate) fn change(&self, mut changes: Map<String, Value>) -> Result<(), String> {
        changes.remove("position");
        let mut loaded = self.loaded.lock();
        let mut next = TzBarSettings::clone(&loaded.settings);
        let mut invalid = None;
        next.overlay(&changes, |name| invalid = Some(name));
        if let Some(name) = invalid {
            return Err(format!("TZ 追踪条设置的值无效：{name}"));
        }
        save(&mut loaded, next)
    }

    pub(crate) fn reset_position(&self) -> Result<(), String> {
        let mut loaded = self.loaded.lock();
        let next = TzBarSettings {
            position: Position::default(),
            ..TzBarSettings::clone(&loaded.settings)
        };
        save(&mut loaded, next)?;
        loaded.placement_revision += 1;
        Ok(())
    }

    /// Records where the user pinned the bar. A failed write still keeps the
    /// new place for this run; `revision` drops a pin that raced with a reset.
    pub(crate) fn pin(&self, position: Position, revision: u64) -> Result<(), String> {
        let mut loaded = self.loaded.lock();
        if loaded.placement_revision != revision || loaded.settings.position == position {
            return Ok(());
        }
        let next = TzBarSettings {
            position,
            ..TzBarSettings::clone(&loaded.settings)
        };
        let saved = save(&mut loaded, next.clone());
        loaded.settings = Arc::new(next);
        saved
    }

    pub(crate) fn save_token(&self, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.len() > MAX_TOKEN_LENGTH {
            return Err("API Token 太长".to_string());
        }
        let protected = if text.is_empty() {
            String::new()
        } else {
            let bytes = crate::commands::crypto::protect_token(text)
                .map_err(|error| format!("加密 API Token 失败：{error}"))?;
            crate::commands::crypto::hex_encode(&bytes)
        };
        let mut loaded = self.loaded.lock();
        if loaded.token == text {
            return Ok(());
        }
        let fields = Map::from_iter([(TOKEN_FIELD.to_string(), Value::String(protected))]);
        loaded.sidecar.save(fields).map_err(not_saved)?;
        loaded.token = text.to_string();
        loaded.token_revision += 1;
        Ok(())
    }
}

fn save(loaded: &mut Loaded, next: TzBarSettings) -> Result<(), String> {
    loaded.sidecar.save(next.fields()?).map_err(not_saved)?;
    loaded.settings = Arc::new(next);
    Ok(())
}

fn not_saved(error: ModuleConfigError) -> String {
    format!("保存 TZ 追踪条设置失败：{error}")
}

/// A Token that another Windows user encrypted cannot be read; it then has to
/// be entered again.
fn read_token(payload: &Map<String, Value>) -> String {
    let Some(protected) = payload.get(TOKEN_FIELD).and_then(Value::as_str) else {
        return String::new();
    };
    if protected.is_empty() {
        return String::new();
    }
    let token = crate::commands::crypto::hex_decode(protected)
        .and_then(|bytes| crate::commands::crypto::unprotect_token(&bytes));
    token.unwrap_or_else(|_| {
        super::log("WARN", "无法解密保存的 API Token，需要重新填写");
        String::new()
    })
}

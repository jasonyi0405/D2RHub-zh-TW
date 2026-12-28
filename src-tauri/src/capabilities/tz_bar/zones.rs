//! Terror Zone schedules and place names. Every source is parsed into the same
//! list of zones, so nothing after this module cares where they came from.

use crate::capabilities::game_overlay::Language;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

const MAX_NAMES: usize = 2;
/// A round whose end is unknown and that nothing follows.
const DEFAULT_ROUND_SECONDS: i64 = 30 * 60;

/// Codes of the 18 default favourites. Two of the places have two codes.
pub(crate) const DEFAULT_FAVORITES: [&str; 20] = [
    "pit",
    "catacombs",
    "secret_cow_level",
    "moo_moo_farm",
    "black_marsh",
    "tal_rashas_tomb",
    "tal_rashas_chamber",
    "duriels_lair",
    "halls_of_the_dead",
    "arcane_sanctuary",
    "canyon_of_the_magi",
    "flayer_jungle",
    "travincal",
    "durance_of_hate",
    "chaos_sanctuary",
    "worldstone_chamber",
    "worldstone_keep",
    "ancients_way",
    "nihlathaks_temple",
    "throne_of_destruction",
];

/// Towns and the uber areas never become terror zones.
const NEVER_TERRORIZED: [&str; 8] = [
    "rogue_encampment",
    "lut_gholein",
    "kurast_docks",
    "pandemonium_fortress",
    "harrogath",
    "matrons_den",
    "forgotten_sands",
    "furnace_of_pain",
];

#[derive(Clone, Debug, Deserialize)]
struct Names {
    #[serde(rename = "zh-tw")]
    traditional: String,
    #[serde(rename = "zh-cn")]
    simplified: String,
    #[serde(rename = "en-us")]
    english: String,
}

impl Names {
    fn in_language(&self, language: Language) -> &str {
        let name = language.choose([&self.traditional, &self.simplified, &self.english]);
        if name.is_empty() {
            &self.english
        } else {
            name
        }
    }
}

/// The official names of every place, by the code d2tz.info uses for it.
struct Gazetteer {
    names: HashMap<String, Names>,
    codes: Vec<String>,
    /// English by the official Traditional Chinese name.
    english: HashMap<String, String>,
}

static GAZETTEER: LazyLock<Gazetteer> = LazyLock::new(|| {
    let source = include_str!("../../../resources/tz-bar/zone-names.json");
    let names: HashMap<String, Names> =
        serde_json::from_str(source).expect("embedded zone names are valid");
    let codes = codes_in_order(source, &names);
    let mut english = HashMap::new();
    for code in &codes {
        let name = &names[code];
        english
            .entry(name.traditional.clone())
            .or_insert_with(|| name.english.clone());
    }
    Gazetteer {
        names,
        codes,
        english,
    }
});

/// Simplified names of the China source to the official Traditional ones.
static CN_NAMES: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../resources/tz-bar/cn-zone-names.json"))
        .expect("embedded China zone names are valid")
});

/// The file lists the places in the order of the acts, which a map forgets.
fn codes_in_order(source: &str, names: &HashMap<String, Names>) -> Vec<String> {
    let mut codes: Vec<(usize, String)> = names
        .keys()
        .map(|code| {
            let at = source.find(&format!("\"{code}\"")).unwrap_or(usize::MAX);
            (at, code.clone())
        })
        .collect();
    codes.sort();
    codes.into_iter().map(|(_, code)| code).collect()
}

/// Spelling, a leading `The_` and a trailing `_Level_1` vary between answers.
pub(crate) fn normalize_code(code: &str) -> String {
    let code = code.to_ascii_lowercase();
    let code = code.strip_prefix("the_").unwrap_or(&code);
    match code.find("_level_") {
        Some(at) if at > 0 && GAZETTEER.names.contains_key(&code[..at]) => code[..at].to_string(),
        _ => code.to_string(),
    }
}

fn code_name(code: &str, language: Language) -> String {
    match GAZETTEER.names.get(&normalize_code(code)) {
        Some(names) => names.in_language(language).to_string(),
        None => code.replace('_', " "),
    }
}

/// The official Traditional name of a place the China source mentions.
fn official_name(simplified: &str) -> String {
    CN_NAMES
        .get(simplified)
        .cloned()
        .unwrap_or_else(|| to_traditional(simplified))
}

fn cn_name(simplified: &str, language: Language) -> String {
    match language {
        Language::Simplified => simplified.to_string(),
        Language::Traditional => official_name(simplified),
        Language::English => {
            let official = official_name(simplified);
            GAZETTEER
                .english
                .get(&official)
                .cloned()
                .unwrap_or(official)
        }
    }
}

/// Character by character, only for places missing from the official table.
#[cfg(target_os = "windows")]
fn to_traditional(text: &str) -> String {
    use windows::core::w;
    use windows::Win32::Foundation::LPARAM;
    use windows::Win32::Globalization::{LCMapStringEx, LCMAP_TRADITIONAL_CHINESE};
    let source: Vec<u16> = text.encode_utf16().collect();
    if source.is_empty() {
        return String::new();
    }
    let mut target = vec![0u16; source.len() * 2 + 2];
    let length = unsafe {
        LCMapStringEx(
            w!("zh-TW"),
            LCMAP_TRADITIONAL_CHINESE,
            &source,
            Some(&mut target),
            None,
            None,
            LPARAM(0),
        )
    };
    match usize::try_from(length) {
        Ok(length) if length > 0 => String::from_utf16_lossy(&target[..length]),
        _ => text.to_string(),
    }
}

#[cfg(not(target_os = "windows"))]
fn to_traditional(text: &str) -> String {
    text.to_string()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ZoneNames {
    /// Codes of d2tz.info.
    Codes(Vec<String>),
    /// Simplified Chinese names of the China source.
    Cn(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Zone {
    pub names: ZoneNames,
    pub start: i64,
    /// The last second that still belongs to it.
    pub end: i64,
}

impl Zone {
    pub(crate) fn cn(names: Vec<String>, start: i64, end: i64) -> Self {
        Self {
            names: ZoneNames::Cn(names),
            start,
            end,
        }
    }

    /// Every place once, in the given language.
    pub(crate) fn places(&self, language: Language) -> Vec<String> {
        let mut places: Vec<String> = Vec::new();
        let mut add = |place: String| {
            if !places.contains(&place) {
                places.push(place);
            }
        };
        match &self.names {
            ZoneNames::Codes(codes) => codes.iter().for_each(|code| add(code_name(code, language))),
            ZoneNames::Cn(names) => names.iter().for_each(|name| add(cn_name(name, language))),
        }
        places
    }

    /// The favourite places among its own, in the given language.
    pub(crate) fn favorite_places(&self, favorites: &Favorites, language: Language) -> Vec<String> {
        let chosen = match &self.names {
            ZoneNames::Codes(codes) => ZoneNames::Codes(
                codes
                    .iter()
                    .filter(|code| favorites.has_code(code))
                    .cloned()
                    .collect(),
            ),
            ZoneNames::Cn(names) => ZoneNames::Cn(
                names
                    .iter()
                    .filter(|name| favorites.has_cn_name(name))
                    .cloned()
                    .collect(),
            ),
        };
        Zone {
            names: chosen,
            ..*self
        }
        .places(language)
    }

    pub(crate) fn is_favorite(&self, favorites: &Favorites) -> bool {
        match &self.names {
            ZoneNames::Codes(codes) => codes.iter().any(|code| favorites.has_code(code)),
            ZoneNames::Cn(names) => names.iter().any(|name| favorites.has_cn_name(name)),
        }
    }

    pub(crate) fn title(&self, favorites: &Favorites, language: Language) -> String {
        let places = self.places(language);
        let mut title = String::new();
        if self.is_favorite(favorites) {
            title.push_str("★ ");
        }
        title.push_str(&places[..places.len().min(MAX_NAMES)].join(", "));
        if places.len() > MAX_NAMES {
            let more = places.len() - MAX_NAMES;
            title.push_str(&language.choose([
                format!(" 及其他 {more} 個"),
                format!(" 及其他 {more} 个"),
                format!(" and {more} more"),
            ]));
        }
        title
    }
}

/// The ticked places. Both sources share one list, kept as codes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Favorites {
    codes: Vec<String>,
    official: Vec<String>,
}

impl Favorites {
    pub(crate) fn new(codes: &[String]) -> Self {
        let codes: Vec<String> = codes.iter().map(|code| normalize_code(code)).collect();
        let mut official: Vec<String> = codes
            .iter()
            .filter_map(|code| GAZETTEER.names.get(code))
            .map(|names| names.traditional.clone())
            .collect();
        official.sort();
        official.dedup();
        Self { codes, official }
    }

    fn has_code(&self, code: &str) -> bool {
        let code = normalize_code(code);
        self.codes.contains(&code)
    }

    /// The China source names single floors, such as 深坑一层 for 地穴.
    fn has_cn_name(&self, simplified: &str) -> bool {
        let name = official_name(simplified);
        self.official.iter().any(|place| {
            name.strip_prefix(place.as_str())
                .is_some_and(|floor| floor.is_empty() || is_floor(floor))
        })
    }
}

fn is_floor(text: &str) -> bool {
    text.strip_prefix('第')
        .and_then(|text| text.strip_suffix('層'))
        .is_some_and(|number| !number.is_empty() && number.chars().count() <= 2)
}

/// One row of the favourites list: a place and all codes it goes by.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Place {
    pub codes: Vec<String>,
    pub names: BTreeMap<&'static str, String>,
}

/// Everything that can be ticked as a favourite, in the order of the acts.
pub(crate) fn favorite_choices() -> Vec<Place> {
    let mut places: Vec<(String, Place)> = Vec::new();
    for code in &GAZETTEER.codes {
        if normalize_code(code) != *code || NEVER_TERRORIZED.contains(&code.as_str()) {
            continue;
        }
        let names = &GAZETTEER.names[code];
        // Sewers exist in two acts under the same names; they stay apart.
        let same_place =
            |place: &Place| place.names["en-US"] == names.english && !code.contains("_act_");
        if let Some((_, place)) = places
            .iter_mut()
            .find(|(name, place)| *name == names.traditional && same_place(place))
        {
            place.codes.push(code.clone());
            continue;
        }
        let act = code
            .rsplit_once("_act_")
            .map(|(_, act)| act)
            .unwrap_or_default();
        let with_act = |name: &str, act_name: String| {
            if act.is_empty() {
                name.to_string()
            } else {
                format!("{name}{act_name}")
            }
        };
        places.push((
            names.traditional.clone(),
            Place {
                codes: vec![code.clone()],
                names: BTreeMap::from([
                    (
                        "zh-TW",
                        with_act(&names.traditional, format!("（第 {act} 幕）")),
                    ),
                    (
                        "zh-CN",
                        with_act(&names.simplified, format!("（第 {act} 幕）")),
                    ),
                    ("en-US", with_act(&names.english, format!(" (Act {act})"))),
                ]),
            },
        ));
    }
    places.into_iter().map(|(_, place)| place).collect()
}

pub(crate) fn is_known_code(code: &str) -> bool {
    GAZETTEER.names.contains_key(code)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Picked<'a> {
    pub current: Option<&'a Zone>,
    pub next: Option<&'a Zone>,
}

/// Chosen by time, never by position in the answer. A long event wins over the
/// ordinary round it overlaps, and what follows starts after it has ended.
pub(crate) fn pick(zones: &[Zone], now: i64) -> Picked<'_> {
    let current = zones
        .iter()
        .filter(|zone| zone.start <= now && zone.end >= now)
        .max_by_key(|zone| zone.end - zone.start);
    let after = current.map_or(now, |zone| zone.end);
    let next = zones
        .iter()
        .filter(|zone| zone.start > after)
        .min_by_key(|zone| zone.start);
    Picked { current, next }
}

impl Picked<'_> {
    /// Minutes never turn into hours: long events count thousands of them.
    pub(crate) fn time_left(&self, now: i64) -> String {
        let until = match (self.current, self.next) {
            (Some(current), _) => current.end + 1,
            (None, Some(next)) => next.start,
            (None, None) => now,
        };
        let left = (until - now).max(0);
        format!("{:02}:{:02}", left / 60, left % 60)
    }

    /// The part of the current round that has passed.
    pub(crate) fn progress(&self, now: i64) -> f64 {
        let Some(current) = self.current else {
            return 0.0;
        };
        let length = current.end + 1 - current.start;
        if length <= 0 {
            return 0.0;
        }
        ((now - current.start) as f64 / length as f64).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TokenProblem {
    Required,
    Expired,
    Invalid,
}

impl TokenProblem {
    pub(crate) fn from_message(message: &str) -> Self {
        let message = message.to_ascii_lowercase();
        if message.contains("expired") {
            Self::Expired
        } else if message.contains("required") {
            Self::Required
        } else {
            Self::Invalid
        }
    }

    pub(crate) fn text(self, language: Language) -> &'static str {
        language.choose(match self {
            Self::Required => ["請填入 API Token", "请填入 API Token", "Enter an API Token"],
            Self::Expired => ["API Token 已過期", "API Token 已过期", "API Token expired"],
            Self::Invalid => ["API Token 無效", "API Token 无效", "API Token not valid"],
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ParseError {
    Token(TokenProblem),
    Format,
}

/// Parses an answer of d2tz.info, or a copy of one.
pub(crate) fn parse_d2tz(body: &str) -> Result<Vec<Zone>, ParseError> {
    let answer: Value = serde_json::from_str(body).map_err(|_| ParseError::Format)?;
    let items = match &answer {
        Value::Array(items) => items,
        Value::Object(error) => {
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_default();
            return Err(if message.to_ascii_lowercase().contains("token") {
                ParseError::Token(TokenProblem::from_message(message))
            } else {
                ParseError::Format
            });
        }
        _ => return Err(ParseError::Format),
    };

    let seconds = |item: &Value, field: &str| {
        let value = item.get(field)?;
        value
            .as_i64()
            .or_else(|| value.as_f64().map(|value| value as i64))
    };
    let mut zones: Vec<(Zone, bool)> = Vec::new();
    for item in items {
        let codes: Vec<String> = match item.get("zone_name") {
            Some(Value::Array(codes)) => codes
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect(),
            Some(Value::String(code)) => vec![code.clone()],
            _ => continue,
        };
        let Some(start) = seconds(item, "time") else {
            continue;
        };
        if codes.is_empty() {
            continue;
        }
        // Ordinary rounds end where the next one starts, events on their last
        // second. Only the latter is kept.
        let end = seconds(item, "end_time").filter(|end| *end > 0);
        let known = end.is_some();
        let end = end.map_or(start, |end| if end % 60 == 0 { end - 1 } else { end });
        zones.push((
            Zone {
                names: ZoneNames::Codes(codes),
                start,
                end,
            },
            known,
        ));
    }
    if zones.is_empty() && !items.is_empty() {
        return Err(ParseError::Format);
    }
    let starts: Vec<i64> = zones.iter().map(|(zone, _)| zone.start).collect();
    Ok(zones
        .into_iter()
        .map(|(mut zone, known)| {
            if !known {
                let next = starts.iter().filter(|start| **start > zone.start).min();
                zone.end = next.copied().unwrap_or(zone.start + DEFAULT_ROUND_SECONDS) - 1;
            }
            zone
        })
        .collect())
}

/// Entries in the China table and in the table of codes.
#[cfg(test)]
pub(super) fn table_sizes() -> (usize, usize) {
    (CN_NAMES.len(), GAZETTEER.names.len())
}

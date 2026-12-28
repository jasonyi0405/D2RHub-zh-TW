//! The skills, their pictures and the reminder sounds, all built into the
//! program. Names and pictures come from the game itself and are never
//! translated here.

use crate::capabilities::game_overlay::Language;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

const LIST: &str = include_str!("../../../../src/features/skillTimer/assets/catalog.json");

macro_rules! files {
    ($folder:literal, $extension:literal: $($id:literal)*) => {
        &[$((
            $id,
            include_bytes!(concat!(
                "../../../../src/features/skillTimer/assets/",
                $folder, "/", $id, $extension
            )) as &[u8],
        )),*]
    };
}

static ICONS: &[(u32, &[u8])] = files!("icons", ".png":
    8 17 19 27 28 40 46 50 51 52 57 58 59 60 62 66 68 71 72 76 77 78 81 82 86 87 88 91 95 116
    117 130 138 146 147 149 150 152 155 223 228 232 233 234 235 244 249 250 254 255 256 257
    258 259 260 261 262 264 265 267 269 270 271 272 274 275 276 277 278 280 375 379 381 384
    385 386 387 389 393 395 396 398 399 400 402
);

static SOUNDS: &[(u32, &[u8])] = files!("sounds", ".wav":
    1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19
);

#[allow(non_snake_case)]
#[derive(Deserialize)]
struct Names {
    zhTW: String,
    zhCN: String,
    enUS: String,
}

impl Names {
    fn choose(&self, language: Language) -> &str {
        language.choose([&self.zhTW, &self.zhCN, &self.enUS])
    }
}

#[derive(Deserialize)]
struct Class {
    id: String,
    #[serde(flatten)]
    names: Names,
}

#[derive(Deserialize)]
pub(super) struct KnownSkill {
    id: u32,
    pub seconds: u32,
    #[serde(flatten)]
    names: Names,
}

#[derive(Deserialize)]
struct List {
    classes: Vec<Class>,
    skills: Vec<KnownSkill>,
}

struct Catalog {
    classes: Vec<Class>,
    skills: HashMap<u32, KnownSkill>,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    let list: List = serde_json::from_str(LIST).expect("the built-in skill list is valid");
    Catalog {
        classes: list.classes,
        skills: list
            .skills
            .into_iter()
            .map(|skill| (skill.id, skill))
            .collect(),
    }
});

pub(super) fn skill(id: u32) -> Option<&'static KnownSkill> {
    CATALOG.skills.get(&id)
}

pub(super) fn skill_name(id: u32, language: Language) -> String {
    skill(id).map_or_else(
        || format!("#{id}"),
        |skill| skill.names.choose(language).to_string(),
    )
}

pub(super) fn class_name(id: &str, language: Language) -> &str {
    CATALOG
        .classes
        .iter()
        .find(|class| class.id == id)
        .map_or("", |class| class.names.choose(language))
}

/// A PNG picture.
pub(super) fn icon(id: u32) -> Option<&'static [u8]> {
    ICONS
        .iter()
        .find(|(known, _)| *known == id)
        .map(|(_, bytes)| *bytes)
}

pub(super) fn icons() -> impl Iterator<Item = (u32, &'static [u8])> {
    ICONS.iter().copied()
}

/// A WAV recording.
pub(super) fn sound(id: u32) -> Option<&'static [u8]> {
    SOUNDS
        .iter()
        .find(|(known, _)| *known == id)
        .map(|(_, bytes)| *bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skill_has_its_picture_and_every_picture_its_skill() {
        assert_eq!(CATALOG.skills.len(), 85);
        assert_eq!(ICONS.len(), 85);
        for (id, bytes) in ICONS {
            assert!(skill(*id).is_some(), "picture {id}");
            let picture =
                image::load_from_memory_with_format(bytes, image::ImageFormat::Png).unwrap();
            assert_eq!((picture.width(), picture.height()), (130, 130), "{id}");
        }
        assert_eq!(CATALOG.classes.len(), 8);
        assert_eq!(SOUNDS.len(), 19);
    }

    #[test]
    fn names_are_the_ones_of_the_list_in_every_language() {
        let list: serde_json::Value = serde_json::from_str(LIST).unwrap();
        for (language, column) in [
            (Language::Traditional, "zhTW"),
            (Language::Simplified, "zhCN"),
            (Language::English, "enUS"),
        ] {
            for entry in list["skills"].as_array().unwrap() {
                let id = entry["id"].as_u64().unwrap() as u32;
                assert_eq!(skill_name(id, language), entry[column].as_str().unwrap());
            }
            for entry in list["classes"].as_array().unwrap() {
                let id = entry["id"].as_str().unwrap();
                assert_eq!(class_name(id, language), entry[column].as_str().unwrap());
            }
        }
    }
}

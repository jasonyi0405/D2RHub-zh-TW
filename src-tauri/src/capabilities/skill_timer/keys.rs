//! Keys, mouse buttons and wheel notches that can start a timer.
//!
//! What was pressed never leaves this module as text: no log, no error.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A Windows virtual key code; wheel notches come after all of them.
pub(crate) type Code = u16;

pub(crate) const WHEEL_UP: Code = 0x100;
pub(crate) const WHEEL_DOWN: Code = 0x101;

pub(crate) const CTRL: u8 = 1;
pub(crate) const SHIFT: u8 = 2;
pub(crate) const ALT: u8 = 4;

const PREFIXES: [(&str, &str, u8); 3] = [
    ("Ctrl+", "C", CTRL),
    ("Shift+", "S", SHIFT),
    ("Alt+", "A", ALT),
];

/// Names in the settings, and what an icon shows when that is shorter.
/// Ctrl, Shift, Alt, Win and the two main mouse buttons are missing on
/// purpose.
const NAMED: [(Code, &str, &str); 43] = [
    (0x04, "Middle", "MID"),
    (0x05, "X1", "M4"),
    (0x06, "X2", "M5"),
    (WHEEL_UP, "WheelUp", "W↑"),
    (WHEEL_DOWN, "WheelDown", "W↓"),
    (0x08, "Backspace", "BS"),
    (0x09, "Tab", "Tab"),
    (0x0C, "Clear", "CLR"),
    (0x0D, "Enter", "ENT"),
    (0x13, "Pause", "PAU"),
    (0x14, "CapsLock", "CAP"),
    (0x1B, "Escape", "ESC"),
    (0x20, "Space", "SPC"),
    (0x21, "PageUp", "PU"),
    (0x22, "PageDown", "PD"),
    (0x23, "End", "END"),
    (0x24, "Home", "HM"),
    (0x25, "Left", "←"),
    (0x26, "Up", "↑"),
    (0x27, "Right", "→"),
    (0x28, "Down", "↓"),
    (0x2D, "Insert", "INS"),
    (0x2E, "Delete", "DEL"),
    (0x5D, "Menu", "APP"),
    (0x6A, "Num*", "N*"),
    (0x6B, "Num+", "N+"),
    (0x6D, "Num-", "N-"),
    (0x6E, "Num.", "N."),
    (0x6F, "Num/", "N/"),
    (0x90, "NumLock", "NUM"),
    (0x91, "ScrollLock", "SCR"),
    (0xBA, ";", ";"),
    (0xBB, "=", "="),
    (0xBC, ",", ","),
    (0xBD, "-", "-"),
    (0xBE, ".", "."),
    (0xBF, "/", "/"),
    (0xC0, "`", "`"),
    (0xDB, "[", "["),
    (0xDC, "\\", "\\"),
    (0xDD, "]", "]"),
    (0xDE, "'", "'"),
    (0xE2, "OEM102", "<"),
];

fn full_name(code: Code) -> Option<String> {
    match code {
        0x30..=0x39 | 0x41..=0x5A => Some(char::from(code as u8).to_string()),
        0x60..=0x69 => Some(format!("Num{}", code - 0x60)),
        0x70..=0x87 => Some(format!("F{}", code - 0x6F)),
        _ => NAMED
            .iter()
            .find(|(known, _, _)| *known == code)
            .map(|(_, name, _)| name.to_string()),
    }
}

fn short_name(code: Code) -> String {
    if let Some((_, _, short)) = NAMED.iter().find(|(known, _, _)| *known == code) {
        return short.to_string();
    }
    match code {
        0x60..=0x69 => format!("N{}", code - 0x60),
        _ => full_name(code).unwrap_or_default(),
    }
}

fn code_of(name: &str) -> Option<Code> {
    if let Some((code, _, _)) = NAMED.iter().find(|(_, known, _)| *known == name) {
        return Some(*code);
    }
    (0x30..=0x87).find(|code| full_name(*code).as_deref() == Some(name))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Press {
    pub code: Code,
    pub modifiers: u8,
}

/// One setting: a key with its modifiers, or nothing. Text this version does
/// not understand is kept as it is and never matches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Shortcut {
    text: String,
    press: Option<Press>,
}

impl Shortcut {
    pub(crate) fn parse(text: &str) -> Self {
        let mut rest = text;
        let mut modifiers = 0;
        while let Some((prefix, _, flag)) = PREFIXES
            .iter()
            .find(|(prefix, _, _)| rest.len() > prefix.len() && rest.starts_with(prefix))
        {
            modifiers |= flag;
            rest = &rest[prefix.len()..];
        }
        let press = code_of(rest).map(|code| Press { code, modifiers });
        let text = match press {
            Some(press) => describe(press),
            None => text.to_string(),
        };
        Self { text, press }
    }

    #[cfg(test)]
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// The abbreviation on an icon, the same in every language.
    pub(crate) fn short(&self) -> String {
        let Some(press) = self.press else {
            return String::new();
        };
        let mut text = String::new();
        for (_, letter, flag) in PREFIXES {
            if press.modifiers & flag != 0 {
                text.push_str(letter);
            }
        }
        if !text.is_empty() {
            text.push('+');
        }
        text + &short_name(press.code)
    }

    /// Modifiers must be the same; `loose` allows more of them to be held.
    pub(crate) fn matches(&self, press: Press, loose: bool) -> bool {
        self.press.is_some_and(|wanted| {
            wanted.code == press.code
                && if loose {
                    press.modifiers & wanted.modifiers == wanted.modifiers
                } else {
                    press.modifiers == wanted.modifiers
                }
        })
    }
}

fn describe(press: Press) -> String {
    let mut text = String::new();
    for (prefix, _, flag) in PREFIXES {
        if press.modifiers & flag != 0 {
            text.push_str(prefix);
        }
    }
    text + &full_name(press.code).unwrap_or_default()
}

impl Serialize for Shortcut {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text)
    }
}

impl<'de> Deserialize<'de> for Shortcut {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(|text| Self::parse(&text))
    }
}

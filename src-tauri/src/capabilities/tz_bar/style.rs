//! Measurements of the bar, taken pixel by pixel from the overlay the user
//! already had. Sizes are not proportional: every font size has its own row.

use crate::capabilities::game_overlay::paint::Rgb;

pub(crate) const LABEL: Rgb = [0xCB, 0xCB, 0xCB];
pub(crate) const TRACK: Rgb = [0x33, 0x33, 0x33];
pub(crate) const TIME: Rgb = [0x90, 0xEE, 0x90];
pub(crate) const CURRENT: Rgb = [0xAF, 0x64, 0xFD];
pub(crate) const NEXT: Rgb = [0xFF, 0x99, 0x00];
pub(super) const BACKGROUND: Rgb = [0x0A, 0x0A, 0x0A];
pub(super) const BORDER: Rgb = [0x5C, 0x41, 0x25];

/// While it can be dragged: a grey base and a dotted outline.
pub(super) const FREE_BACKGROUND: Rgb = [0x34, 0x34, 0x34];
pub(super) const FREE_DOT: Rgb = [0xB2, 0xB2, 0xB2];
pub(super) const FREE_GAP: Rgb = [0x40, 0x40, 0x40];
pub(super) const FREE_BACKGROUND_ALPHA: f64 = 0.31;
pub(super) const FREE_DOT_ALPHA: f64 = 0.43;
pub(super) const FREE_GAP_ALPHA: f64 = 0.12;

// These do not change with the font size.
pub(super) const PAD: i32 = 11;
pub(super) const BAR_HEIGHT: i32 = 4;
/// The progress bar and the 12 pixels between it and the text.
pub(super) const BAR_SPACE: i32 = 16;
pub(super) const ROW_GAP: i32 = 10;
pub(super) const LABEL_GAP: i32 = 8;
pub(super) const GROUP_GAP: i32 = 10;
pub(super) const RADIUS: f64 = 6.0;

/// Client height of the window everything was measured on.
pub(crate) const REFERENCE_HEIGHT: f64 = 2018.0;
const REFERENCE_DPI: f64 = 192.0;
/// Below this the text would be unreadable on a small window.
const SMALLEST_SCALED: f64 = 22.0;

/// Em heights and drawing origins from the top of the bar, for a horizontal
/// bar whose progress bar is below the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Size {
    pub setting: u32,
    pub digit: i32,
    pub cjk: i32,
    pub label: i32,
    pub row: i32,
    pub first_label_top: i32,
    pub label_top: i32,
    pub digit_top: i32,
    pub cjk_top: i32,
    /// Digits and commas between Chinese characters.
    pub mixed_top: i32,
}

const fn size(setting: u32, ems: [i32; 3], row: i32, tops: [i32; 5]) -> Size {
    Size {
        setting,
        digit: ems[0],
        cjk: ems[1],
        label: ems[2],
        row,
        first_label_top: tops[0],
        label_top: tops[1],
        digit_top: tops[2],
        cjk_top: tops[3],
        mixed_top: tops[4],
    }
}

pub(crate) const SIZES: [Size; 10] = [
    size(12, [13, 13, 13], 19, [11, 11, 13, 11, 11]),
    size(14, [13, 13, 13], 19, [11, 11, 13, 11, 11]),
    size(16, [13, 13, 13], 19, [11, 11, 13, 11, 11]),
    size(18, [16, 16, 13], 24, [14, 14, 13, 11, 11]),
    size(20, [20, 20, 16], 29, [14, 14, 13, 11, 11]),
    size(22, [20, 20, 20], 29, [11, 11, 13, 11, 11]),
    size(24, [24, 24, 20], 34, [13, 14, 13, 10, 11]),
    size(28, [24, 25, 24], 34, [10, 10, 14, 9, 11]),
    size(32, [29, 29, 29], 38, [8, 8, 14, 8, 11]),
    size(36, [37, 36, 29], 56, [17, 17, 15, 13, 11]),
];

impl Size {
    /// The largest size that is not above `setting`.
    pub(crate) fn at_most(setting: f64) -> Self {
        SIZES
            .into_iter()
            .rev()
            .find(|size| f64::from(size.setting) <= setting + 0.01)
            .unwrap_or(SIZES[0])
    }
}

/// How the bar adapts to one game window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fit {
    pub size: Size,
    /// Pixels per position unit.
    pub scale: f64,
}

impl Fit {
    /// Follows the height of the game window, whatever the display scale is;
    /// or stays the same on every window, as measured at 200 %.
    pub(crate) fn new(font_size: u32, follow_window: bool, client_height: i32, dpi: u32) -> Self {
        let setting = f64::from(font_size);
        let (ratio, smallest) = if follow_window {
            let ratio = f64::from(client_height) / REFERENCE_HEIGHT;
            (ratio, SMALLEST_SCALED.min(setting))
        } else {
            (f64::from(dpi) / REFERENCE_DPI, 0.0)
        };
        Self {
            size: Size::at_most((setting * ratio).max(smallest)),
            scale: ratio * REFERENCE_HEIGHT / super::settings::UNITS_PER_HEIGHT,
        }
    }
}

/// Width of one Chinese character. Bold ones are a little wider than high.
pub(super) fn pitch(em: i32, bold: bool) -> f64 {
    let height = f64::from(em);
    if !bold {
        return height;
    }
    match em {
        13 => 13.25,
        16 => 16.0 + 1.0 / 3.0,
        20 => 20.375,
        24 => 24.5,
        25 => 25.5,
        29 => 29.0 + 7.0 / 12.0,
        36 => 36.75,
        _ => height * 49.0 / 48.0,
    }
}

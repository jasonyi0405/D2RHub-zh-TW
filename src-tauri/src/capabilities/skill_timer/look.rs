//! Measurements of the panel, taken pixel by pixel from the overlay the user
//! already had, on a window whose client area is 2018 high at 200 %.

use super::settings::Look;
use crate::capabilities::game_overlay::paint::Rgb;

pub(super) const PAD: i32 = 11;
const SMALLEST_PAD: i32 = 4;
const GAP: f64 = 2.0;
/// Room above the icons for the name of the profile.
const NAME_ROW: i32 = 25;
const SMALL_NAME_ROW: i32 = 21;
pub(super) const NAME_EM: i32 = 13;

pub(super) const IDLE_ALPHA: f32 = 160.0 / 255.0;
pub(super) const SWEEP_ALPHA: f32 = 155.0 / 255.0;
pub(super) const SWEEP_RADIUS: f64 = 4.0;
pub(super) const FLASH_ALPHA: f32 = 120.0 / 255.0;
pub(super) const FLASH: Rgb = [255, 0, 0];

pub(super) const TIMER: Rgb = [255, 255, 0];
pub(super) const FIRST_KEY: Rgb = [255, 255, 255];
pub(super) const SECOND_KEY: Rgb = [0xB8, 0xD4, 0xF0];
pub(super) const NAME: Rgb = [0xDD, 0xDD, 0xDD];
/// The second key is this much smaller than the first.
pub(super) const SECOND_KEY_SIZE: f64 = 0.85;

pub(super) const RADIUS: f64 = 6.0;
pub(super) const BACKGROUND: Rgb = [0x0A, 0x0A, 0x0A];
pub(super) const BORDER: Rgb = [0xAA, 0x76, 0x3A];
pub(super) const BORDER_SHARE: f64 = 0.5;

/// While it can be moved: a grey base and a dotted outline.
pub(super) const FREE_BACKGROUND: Rgb = [0x33, 0x33, 0x33];
pub(super) const FREE_BACKGROUND_ALPHA: f64 = 80.0 / 255.0;
pub(super) const FREE_DOT: Rgb = [0xB2, 0xB2, 0xB2];
pub(super) const FREE_DOT_ALPHA: f64 = 0.43;
pub(super) const FREE_GAP: Rgb = [0x40, 0x40, 0x40];
pub(super) const FREE_GAP_ALPHA: f64 = 0.12;

pub(super) const BAR_PAD: f64 = 4.0;
pub(super) const BAR_HEIGHT: f64 = 4.0;
pub(super) const BAR_LEFT: Rgb = [1, 211, 241];
pub(super) const BAR_RIGHT: Rgb = [1, 135, 241];
pub(super) const BAR_TRACK_ALPHA: f32 = 185.0 / 255.0;
pub(super) const BAR_EDGE: Rgb = [30, 29, 28];
pub(super) const BAR_EDGE_ALPHA: f32 = 205.0 / 255.0;
/// Corners of the bar are a little rounded.
pub(super) const BAR_CORNER: f32 = 0.42;

/// The countdown in the middle of the screen, from the top of the window.
pub(super) const CENTER_Y: f64 = 0.35;

pub(super) const SHADOW_SIGMA: f64 = 1.45;
pub(super) const SHADOW_ALPHA: f32 = 0.80;

const REFERENCE_HEIGHT: f64 = 2018.0;
const REFERENCE_DPI: f64 = 192.0;
const SMALLEST_ICON: u32 = 32;
/// A timer alone on a small icon is not written smaller than this setting.
const READABLE_FONT: u32 = 18;

/// Em heights from large to small. The bitmap font exists down to 13; smaller
/// ones are drawn large and shrunk.
pub(super) const EMS: [i32; 9] = [37, 29, 24, 20, 16, 13, 12, 11, 10];
const SMALLEST_EM: i32 = 10;

pub(super) fn round(value: f64) -> i32 {
    value.round_ties_even() as i32
}

/// The em height the bitmap font really has for a font size.
pub(super) fn em(setting: f64) -> i32 {
    match setting {
        size if size < 17.99 => 13,
        size if size < 19.99 => 16,
        size if size < 23.99 => 20,
        size if size < 29.99 => 24,
        size if size < 35.99 => 29,
        _ => 37,
    }
}

/// Follows the height of the game window, whatever the display scale is; or
/// stays the same on every window, as measured at 200 %.
pub(super) fn scale(client_height: i32, follow: bool, dpi: u32) -> f64 {
    if follow {
        f64::from(client_height) / REFERENCE_HEIGHT
    } else {
        f64::from(dpi) / REFERENCE_DPI
    }
}

pub(super) fn icon_pixels(setting: u32, scale: f64) -> i32 {
    round(f64::from(setting) * scale).max(setting.min(SMALLEST_ICON) as i32)
}

/// Text shrinks as much as the icons, so a small window keeps the layout of
/// the large one.
pub(super) fn text_em(setting: f64, scale: f64) -> i32 {
    if scale >= 1.0 {
        return em(setting * scale);
    }
    let wanted = f64::from(em(setting)) * scale * 1.06;
    EMS.into_iter()
        .find(|size| f64::from(*size) <= wanted)
        .unwrap_or(SMALLEST_EM)
}

/// `alone` means no key shares the icon; `fits` whether the longest time does.
pub(super) fn timer_em(
    setting: u32,
    scale: f64,
    alone: bool,
    mut fits: impl FnMut(i32) -> bool,
) -> i32 {
    let mut wanted = text_em(f64::from(setting), scale);
    if scale >= 1.0 {
        return wanted;
    }
    if alone {
        wanted = wanted.max(em(f64::from(setting.min(READABLE_FONT))));
    }
    EMS.into_iter()
        .filter(|size| *size <= wanted)
        .find(|size| fits(*size))
        .unwrap_or(SMALLEST_EM)
}

pub(super) fn next_smaller(em: i32) -> i32 {
    EMS.into_iter()
        .find(|size| *size < em)
        .unwrap_or(SMALLEST_EM)
}

/// Between text and the edge of its icon.
pub(super) fn text_margin(icon: i32) -> i32 {
    ((f64::from(icon) * 0.025 + 0.5).floor() as i32).max(2)
}

/// Pixels of everything around the icons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Metrics {
    pub icon: i32,
    pub pad: i32,
    pub gap: i32,
    /// Zero while the name is not shown.
    pub name_row: i32,
    pub per_row: i32,
}

impl Metrics {
    pub(super) fn new(look: &Look, per_row: u32, scale: f64) -> Self {
        Self {
            icon: icon_pixels(look.icon, scale),
            pad: round(f64::from(PAD) * scale.min(1.0)).max(SMALLEST_PAD),
            gap: round(GAP * scale).max(1),
            name_row: match look.show_name {
                false => 0,
                true if scale >= 0.8 => NAME_ROW,
                true => SMALL_NAME_ROW,
            },
            per_row: per_row.max(1) as i32,
        }
    }

    /// Size of the whole panel; `name_width` is that of the shown name.
    pub(super) fn size(&self, count: usize, name_width: Option<i32>) -> (i32, i32) {
        let count = count as i32;
        let columns = count.min(self.per_row).max(1);
        let rows = (count + self.per_row - 1) / self.per_row;
        let length = |number: i32| number * self.icon + (number - 1).max(0) * self.gap;
        let width = length(columns).max(name_width.map_or(0, |width| width + 8));
        (
            width + self.pad * 2,
            length(rows) + self.pad * 2 + self.name_row,
        )
    }

    /// Top left corner of one icon.
    pub(super) fn cell(&self, index: usize) -> (i32, i32) {
        let index = index as i32;
        let step = self.icon + self.gap;
        (
            self.pad + index % self.per_row * step,
            self.pad + self.name_row + index / self.per_row * step,
        )
    }
}

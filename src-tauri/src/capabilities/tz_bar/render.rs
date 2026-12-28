//! Lays out the bar and paints it into one premultiplied bitmap.

use super::settings::{Group, Order};
use super::style::{self, Size};
use crate::capabilities::game_overlay::paint::{Bitmap, Rgb};
use crate::capabilities::game_overlay::text::{is_chinese, Calibrated, TextEngine};

/// Everything about the look that does not change with the time.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Look {
    pub order: Order,
    pub show_current: bool,
    pub vertical: bool,
    /// Which side the lines of a vertical bar share: 0 left, 0.5, 1 right.
    pub align: f64,
    pub bold: bool,
    /// An installed font instead of the calibrated pair.
    pub font: Option<String>,
    pub time_color: Rgb,
    pub current_color: Rgb,
    pub next_color: Rgb,
    pub show_progress: bool,
    pub progress_on_top: bool,
    pub background_opacity: u32,
    /// Grey base and dotted outline: the bar can be moved right now.
    pub movable: bool,
}

/// One label with its value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Entry {
    pub label: String,
    pub value: String,
    /// Keeps its place without being painted, for the blinking reminder.
    pub blank: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Content {
    pub remaining: Entry,
    pub current: Entry,
    pub next: Entry,
    pub progress: f64,
}

impl Content {
    fn entry(&self, group: Group) -> &Entry {
        match group {
            Group::Remaining => &self.remaining,
            Group::Current => &self.current,
            Group::Next => &self.next,
        }
    }
}

/// Exact widths of a label and its value, and the whole pixels they occupy.
struct Widths {
    label: f64,
    label_box: i32,
    value_box: i32,
}

impl Widths {
    fn new(label: f64, value: f64) -> Self {
        let whole = |width: f64| (width - 0.01).ceil() as i32;
        Self {
            label,
            label_box: whole(label),
            value_box: whole(value),
        }
    }

    fn total(&self) -> i32 {
        self.label_box + style::LABEL_GAP + self.value_box
    }
}

pub(super) struct Renderer {
    text: TextEngine,
}

impl Renderer {
    pub(super) fn new() -> Result<Self, String> {
        Ok(Self {
            text: TextEngine::new()?,
        })
    }

    pub(super) fn chosen_faces(&mut self) -> (String, String) {
        self.text.chosen_faces()
    }

    pub(super) fn has_font(&self, family: &str) -> bool {
        self.text.has_font(family)
    }

    pub(super) fn render(
        &mut self,
        look: &Look,
        content: &Content,
        size: &Size,
    ) -> Result<Bitmap, String> {
        let groups: Vec<Group> = look
            .order
            .groups()
            .into_iter()
            .filter(|group| look.show_current || *group != Group::Current)
            .collect();
        let mut widths = Vec::with_capacity(groups.len());
        for group in &groups {
            widths.push(self.measure(look, content.entry(*group), size)?);
        }

        let custom = match &look.font {
            Some(face) => {
                let value = self.text.line(face, size.cjk, look.bold)?;
                let label = self.text.line(face, size.label, look.bold)?;
                let baseline = value.baseline.max(label.baseline);
                let below = (value.height - value.baseline).max(label.height - label.baseline);
                Some((face.as_str(), baseline, (baseline + below).ceil() as i32))
            }
            None => None,
        };
        let row = custom.map_or(size.row, |(_, _, row)| row);

        let count = groups.len() as i32;
        let (rows, text_width) = if look.vertical {
            (count, widths.iter().map(Widths::total).max().unwrap_or(0))
        } else {
            let gaps = style::GROUP_GAP * (count - 1).max(0);
            (1, widths.iter().map(Widths::total).sum::<i32>() + gaps)
        };
        let width = style::PAD * 2 + text_width;
        let height = style::PAD * 2
            + rows * row
            + (rows - 1) * style::ROW_GAP
            + if look.show_progress {
                style::BAR_SPACE
            } else {
                0
            };
        let mut canvas = Bitmap {
            width,
            height,
            pixels: vec![0; (width * height * 4) as usize],
        };

        let mut left = style::PAD;
        let mut down = if look.show_progress && look.progress_on_top {
            style::BAR_SPACE
        } else {
            0
        };
        for (group, widths) in groups.iter().zip(&widths) {
            let room = width - style::PAD * 2 - widths.total();
            if look.vertical {
                left = style::PAD
                    + match look.align {
                        align if align <= 0.0 => 0,
                        align if align >= 1.0 => room,
                        _ => room / 2,
                    };
            }
            let entry = content.entry(*group);
            let color = match group {
                Group::Remaining => look.time_color,
                Group::Current => look.current_color,
                Group::Next => look.next_color,
            };
            let label_left = f64::from(left + widths.label_box) - widths.label;
            let value_left = f64::from(left + widths.label_box + style::LABEL_GAP);
            if let Some((face, baseline, _)) = custom {
                let baseline = f64::from(style::PAD + down) + baseline;
                self.text.draw_font(
                    &mut canvas,
                    (label_left, baseline),
                    &entry.label,
                    (face, size.label, look.bold),
                    style::LABEL,
                )?;
                if !entry.blank {
                    self.text.draw_font(
                        &mut canvas,
                        (value_left, baseline),
                        &entry.value,
                        (face, size.cjk, look.bold),
                        color,
                    )?;
                }
            } else {
                let mut label = label_type(size, &entry.label, *group == Group::Remaining);
                let mut value = value_type(size, &entry.value);
                for at in [&mut label, &mut value] {
                    at.cjk_top += down;
                    at.digit_top += down;
                }
                self.text.draw(
                    &mut canvas,
                    label_left,
                    &entry.label,
                    &label,
                    look.bold,
                    style::LABEL,
                )?;
                if !entry.blank {
                    self.text.draw(
                        &mut canvas,
                        value_left,
                        &entry.value,
                        &value,
                        look.bold,
                        color,
                    )?;
                }
            }
            if look.vertical {
                down += row + style::ROW_GAP;
            } else {
                left += widths.total() + style::GROUP_GAP;
            }
        }

        if look.show_progress {
            draw_progress(&mut canvas, look, content.progress);
        }
        if look.background_opacity > 0 || look.movable {
            draw_background(&mut canvas, look);
        }
        Ok(canvas)
    }

    fn measure(&mut self, look: &Look, entry: &Entry, size: &Size) -> Result<Widths, String> {
        if let Some(face) = &look.font {
            return Ok(Widths::new(
                self.text
                    .measure_font(&entry.label, face, size.label, look.bold)?,
                self.text
                    .measure_font(&entry.value, face, size.cjk, look.bold)?,
            ));
        }
        let label = label_type(size, &entry.label, false);
        let value = value_type(size, &entry.value);
        Ok(Widths::new(
            self.text.measure(&entry.label, &label, look.bold),
            self.text.measure(&entry.value, &value, look.bold),
        ))
    }
}

/// English labels use the em height and the origin of the digits, so they stay
/// on one line with what follows.
fn label_type(size: &Size, text: &str, first: bool) -> Calibrated {
    let chinese = is_chinese(text);
    Calibrated {
        digit: if chinese { size.label } else { size.digit },
        cjk: size.label,
        cjk_top: if first {
            size.first_label_top
        } else {
            size.label_top
        },
        digit_top: if chinese { 0 } else { size.digit_top },
    }
}

fn value_type(size: &Size, text: &str) -> Calibrated {
    Calibrated {
        digit: size.digit,
        cjk: size.cjk,
        cjk_top: size.cjk_top,
        digit_top: if is_chinese(text) {
            size.mixed_top
        } else {
            size.digit_top
        },
    }
}

fn draw_progress(canvas: &mut Bitmap, look: &Look, progress: f64) {
    let top = if look.progress_on_top {
        style::PAD
    } else {
        canvas.height - style::PAD - style::BAR_HEIGHT
    };
    let filled = progress_pixels(canvas.width, progress);
    for y in top..top + style::BAR_HEIGHT {
        for x in 0..canvas.width - style::PAD * 2 {
            let color = if x < filled {
                look.time_color
            } else {
                style::TRACK
            };
            canvas.set(style::PAD + x, y, color);
        }
    }
}

fn progress_pixels(width: i32, progress: f64) -> i32 {
    (f64::from(width - style::PAD * 2) * progress).round_ties_even() as i32
}

/// Lies under everything already painted.
fn draw_background(canvas: &mut Bitmap, look: &Look) {
    let (width, height) = (canvas.width, canvas.height);
    let opacity = f64::from(look.background_opacity) / 100.0;
    let radius = style::RADIUS;
    let outside = |at: i32, length: i32| {
        let at = f64::from(at) + 0.5;
        (radius - at)
            .max(at - (f64::from(length) - radius))
            .max(0.0)
    };
    for y in 0..height {
        for x in 0..width {
            let (far_x, far_y) = (outside(x, width), outside(y, height));
            let distance = far_x.hypot(far_y);
            let coverage = (radius + 0.5 - distance).clamp(0.0, 1.0);
            let corner = far_x > 0.0 && far_y > 0.0;
            let edge = x == 0
                || y == 0
                || x == width - 1
                || y == height - 1
                || (corner && distance > radius - 1.0);
            let (color, alpha) = if look.movable {
                let along = if y == 0 || y == height - 1 { x } else { y };
                if !edge {
                    let own = opacity > style::FREE_BACKGROUND_ALPHA;
                    let color = if own {
                        style::BACKGROUND
                    } else {
                        style::FREE_BACKGROUND
                    };
                    (color, opacity.max(style::FREE_BACKGROUND_ALPHA))
                } else if corner || along % 3 == 2 {
                    (style::FREE_DOT, style::FREE_DOT_ALPHA)
                } else {
                    (style::FREE_GAP, style::FREE_GAP_ALPHA)
                }
            } else if edge {
                (style::BORDER, opacity)
            } else {
                (style::BACKGROUND, opacity)
            };
            let at = ((y * width + x) * 4) as usize;
            let pixel = &mut canvas.pixels[at..at + 4];
            let share = alpha * coverage * f64::from(255 - pixel[3]) / 255.0;
            let mut add = |channel: usize, value: u8| {
                let more = (f64::from(value) * share).round_ties_even() as u16;
                pixel[channel] = (u16::from(pixel[channel]) + more).min(255) as u8;
            };
            add(0, color[2]);
            add(1, color[1]);
            add(2, color[0]);
            add(3, 255);
        }
    }
}

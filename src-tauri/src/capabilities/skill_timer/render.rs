//! Lays out the panel and paints it into one premultiplied bitmap.
//!
//! Countdowns repaint up to thirty times a second, so pictures, letters and
//! angles are kept, and only icons that changed are painted again.

use super::catalog;
use super::letters::{Letters, Window};
use super::look::{self, Metrics};
use super::settings::{Corner, Effect, Look};
use crate::capabilities::game_overlay::paint::{Bitmap, Rgb};
use std::collections::HashMap;
use std::rc::Rc;

/// Steps of the radial sweep and of the bar: half a degree.
const STEPS: f64 = 720.0;
const CACHED_SIZES: usize = 8;

/// One icon with what is written on it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Cell {
    pub skill: u32,
    pub first_key: String,
    pub second_key: String,
    /// Milliseconds left, while the timer runs.
    pub left: Option<i64>,
    pub total: i64,
    pub warning: bool,
}

/// Everything that decides where things are, besides the icons.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Layout {
    pub look: Look,
    pub per_row: u32,
    pub name: String,
    pub scale: f64,
}

pub(super) fn clock(left: i64, minutes: bool) -> String {
    let seconds = left.div_euclid(1_000);
    if minutes {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    } else {
        seconds.to_string()
    }
}

/// Blue, green, red and coverage from 0 to 255, premultiplied.
type Pixel = [f32; 4];

struct Canvas {
    width: i32,
    height: i32,
    pixels: Vec<Pixel>,
}

fn over(pixel: &mut Pixel, [red, green, blue]: Rgb, alpha: f32) {
    let keep = 1.0 - alpha;
    for (value, color) in pixel.iter_mut().zip([blue, green, red, 255]) {
        *value = *value * keep + f32::from(color) * alpha;
    }
}

/// Only colours what is there: never beyond the rounded corners of an icon.
fn atop(pixel: &mut Pixel, [red, green, blue]: Rgb, alpha: f32) {
    let keep = 1.0 - alpha;
    let share = alpha * pixel[3] / 255.0;
    for (value, color) in pixel[..3].iter_mut().zip([blue, green, red]) {
        *value = *value * keep + f32::from(color) * share;
    }
}

fn under(pixel: &mut Pixel, [red, green, blue]: Rgb, alpha: f64) {
    let share = alpha as f32 * (1.0 - pixel[3] / 255.0);
    for (value, color) in pixel.iter_mut().zip([blue, green, red, 255]) {
        *value += f32::from(color) * share;
    }
}

impl Canvas {
    fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0.0; 4]; (width * height) as usize],
        }
    }

    fn at(&mut self, x: i32, y: i32) -> &mut Pixel {
        &mut self.pixels[(y * self.width + x) as usize]
    }

    fn row(&mut self, x: i32, y: i32, length: i32) -> &mut [Pixel] {
        let start = (y * self.width + x) as usize;
        &mut self.pixels[start..start + length as usize]
    }

    fn bitmap(&self, behind: Option<Behind>) -> Bitmap {
        let mut bitmap = Bitmap {
            width: self.width,
            height: self.height,
            pixels: vec![0; self.pixels.len() * 4],
        };
        self.finish((0, 0), (self.width, self.height), behind, &mut bitmap);
        bitmap
    }

    /// Brings one part of `bitmap` up to date, with what lies behind it.
    fn finish(
        &self,
        (left, top): (i32, i32),
        (width, height): (i32, i32),
        behind: Option<Behind>,
        bitmap: &mut Bitmap,
    ) {
        for y in top..top + height {
            let start = (y * self.width + left) as usize;
            let end = start + width as usize;
            let finished = bitmap.pixels[start * 4..end * 4].as_chunks_mut::<4>().0;
            for (x, (pixel, bytes)) in (left..).zip(self.pixels[start..end].iter().zip(finished)) {
                let mut pixel = *pixel;
                if let Some(behind) = behind.filter(|_| pixel[3] < 255.0) {
                    behind.show(&mut pixel, (x, y), (self.width, self.height));
                }
                *bytes = pixel.map(byte);
            }
        }
    }
}

/// Rounds half to even. `round_ties_even` is a slow call on processors the
/// program has to run on, and this is done for every pixel.
fn byte(value: f32) -> u8 {
    // From here on the distance between two numbers is one.
    const WHOLE: f32 = 12_582_912.0;
    (value.clamp(0.0, 255.0) + WHOLE).to_bits() as u8
}

/// A text with the place of its box inside an icon.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TextBox {
    pub text: String,
    pub em: i32,
    pub second: bool,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    /// Rows the strokes really use, inside the icon.
    pub ink: (i32, i32),
}

impl TextBox {
    pub(super) fn touches(&self, other: &Self) -> bool {
        self.left < other.left + other.width
            && other.left < self.left + self.width
            && self.ink.0 < other.ink.1
            && other.ink.0 < self.ink.1
    }
}

/// Em heights shared by the whole panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fonts {
    pub keys: bool,
    pub timer: i32,
    pub first_key: i32,
    pub second_key: i32,
}

/// Boxes of a text and, below it, a second one.
pub(super) fn boxes(
    letters: &mut Letters,
    icon: i32,
    corner: Corner,
    texts: [(&str, i32); 2],
) -> Result<Vec<TextBox>, String> {
    let margin = look::text_margin(icon);
    // The first line keeps its room even when only the second one is there.
    let mut heights = [letters.height(texts[0].1), 0];
    if !texts[1].0.is_empty() {
        heights[1] = letters.height(texts[1].1);
    }
    let mut top = if corner.is_top() {
        margin
    } else {
        icon - margin - heights[0] - heights[1]
    };
    let mut found = Vec::with_capacity(2);
    for (line, (text, em)) in texts.into_iter().enumerate() {
        if !text.is_empty() {
            let width = letters.width(text, em);
            let ink = letters.ink(em)?;
            found.push(TextBox {
                text: text.to_string(),
                em,
                second: line == 1,
                left: if corner.is_right() {
                    icon - margin - width
                } else {
                    margin
                },
                top,
                width,
                ink: (top + ink.0, top + ink.1),
            });
        }
        top += heights[line];
    }
    Ok(found)
}

fn timer_box(
    letters: &mut Letters,
    icon: i32,
    look: &Look,
    time: i64,
    em: i32,
) -> Result<TextBox, String> {
    let text = clock(time, look.minutes);
    let mut found = boxes(letters, icon, look.timer_pos, [(&text, em), ("", 0)])?;
    Ok(found.remove(0))
}

impl Fonts {
    pub(super) fn new(
        letters: &mut Letters,
        cells: &[Cell],
        look: &Look,
        icon: i32,
        scale: f64,
        keys: bool,
    ) -> Result<Self, String> {
        let keys = keys && look.show_key;
        let has_keys = cells
            .iter()
            .any(|cell| !cell.first_key.is_empty() || !cell.second_key.is_empty());
        let longest = cells
            .iter()
            .map(|cell| clock(cell.total, look.minutes))
            .fold(String::new(), |longest, text| {
                if text.len() > longest.len() {
                    text
                } else {
                    longest
                }
            });
        let room = icon - look::text_margin(icon) * 2;
        let key_font = f64::from(look.key_font);
        let mut fonts = Self {
            keys,
            timer: look::timer_em(look.timer_font, scale, !keys || !has_keys, |em| {
                letters.width(&longest, em) <= room
            }),
            first_key: look::text_em(key_font, scale),
            second_key: look::text_em(key_font * look::SECOND_KEY_SIZE, scale),
        };
        if scale >= 1.0 || !keys || !look.show_timer {
            return Ok(fonts);
        }
        // On a small window the larger of the two gives way, step by step.
        while (fonts.first_key > 10 || fonts.timer > 10)
            && fonts.key_meets_timer(letters, cells, look, icon)?
        {
            if fonts.first_key >= fonts.timer {
                fonts.first_key = look::next_smaller(fonts.first_key);
            } else {
                fonts.timer = look::next_smaller(fonts.timer);
            }
            fonts.second_key = fonts.second_key.min(fonts.first_key);
        }
        Ok(fonts)
    }

    fn key_meets_timer(
        &self,
        letters: &mut Letters,
        cells: &[Cell],
        look: &Look,
        icon: i32,
    ) -> Result<bool, String> {
        for cell in cells.iter().filter(|cell| !cell.first_key.is_empty()) {
            let key = boxes(
                letters,
                icon,
                look.key_pos,
                [(&cell.first_key, self.first_key), ("", 0)],
            )?;
            let timer = timer_box(letters, icon, look, cell.total, self.timer)?;
            if key[0].touches(&timer) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// The keys to write on an icon. On a small window the countdown comes first:
/// while it runs, the second key shrinks and, if that is not enough, is left
/// out. The longest time decides, so nothing comes and goes on the way.
pub(super) fn key_boxes(
    letters: &mut Letters,
    icon: i32,
    cell: &Cell,
    look: &Look,
    scale: f64,
    fonts: &Fonts,
) -> Result<Vec<TextBox>, String> {
    let first = (cell.first_key.as_str(), fonts.first_key);
    let second = cell.second_key.as_str();
    let all = boxes(
        letters,
        icon,
        look.key_pos,
        [first, (second, fonts.second_key)],
    )?;
    if scale >= 1.0 || cell.left.is_none() || !look.show_timer || second.is_empty() {
        return Ok(all);
    }
    let timer = timer_box(letters, icon, look, cell.total, fonts.timer)?;
    for em in look::EMS.into_iter().filter(|em| *em <= fonts.second_key) {
        let tried = boxes(letters, icon, look.key_pos, [first, (second, em)])?;
        if tried.last().is_some_and(|last| !last.touches(&timer)) {
            return Ok(tried);
        }
    }
    boxes(letters, icon, look.key_pos, [first, ("", 0)])
}

/// Angles of the sixteen points every pixel of a square is tested at, and how
/// much the rounded corners leave of it.
struct Sweep {
    angles: Vec<[f32; 16]>,
    corners: Vec<f32>,
}

impl Sweep {
    fn new(side: i32) -> Self {
        let center = f64::from(side) / 2.0;
        let (mut angles, mut corners) = (Vec::new(), Vec::new());
        for y in 0..side {
            for x in 0..side {
                let mut points = [0.0; 16];
                for (at, angle) in points.iter_mut().enumerate() {
                    let across = f64::from(x) + (f64::from(at as i32 % 4) + 0.5) / 4.0 - center;
                    let up = center - (f64::from(y) + (f64::from(at as i32 / 4) + 0.5) / 4.0);
                    let turn = across.atan2(up);
                    *angle = if turn < 0.0 {
                        turn + std::f64::consts::TAU
                    } else {
                        turn
                    } as f32;
                }
                angles.push(points);
                corners.push(rounded(x, y, side, side, look::SWEEP_RADIUS).coverage as f32);
            }
        }
        Self { angles, corners }
    }
}

struct Rounded {
    coverage: f64,
    /// Inside the square of a corner, and how far from the centre of its arc.
    corner: Option<f64>,
}

fn rounded(x: i32, y: i32, width: i32, height: i32, radius: f64) -> Rounded {
    let outside = |at: i32, length: i32| {
        let at = f64::from(at) + 0.5;
        (radius - at)
            .max(at - (f64::from(length) - radius))
            .max(0.0)
    };
    let (across, down) = (outside(x, width), outside(y, height));
    let distance = across.hypot(down);
    Rounded {
        coverage: (radius + 0.5 - distance).clamp(0.0, 1.0),
        corner: (across > 0.0 && down > 0.0).then_some(distance),
    }
}

fn steps(left: i64, total: i64) -> i32 {
    (left as f64 / total as f64 * STEPS).floor() as i32
}

/// What an icon looked like when it was painted last.
#[derive(Clone, PartialEq)]
struct Shown {
    seconds: i64,
    step: i32,
    flash: bool,
    running: bool,
}

impl Shown {
    fn new(cell: &Cell, look: &Look, flash: bool) -> Self {
        let Some(left) = cell.left else {
            return Self {
                seconds: -1,
                step: 0,
                flash: false,
                running: false,
            };
        };
        Self {
            seconds: if look.show_timer {
                left.div_euclid(1_000)
            } else {
                0
            },
            step: match look.effect {
                Effect::None => 0,
                _ => steps(left, cell.total),
            },
            flash: cell.warning && flash,
            running: true,
        }
    }
}

struct Kept {
    layout: Layout,
    /// The icons without what changes while a timer runs.
    fixed: Vec<Cell>,
    fonts: Fonts,
    shown: Vec<Shown>,
    canvas: Canvas,
    /// The canvas on its background, once it was painted.
    finished: Option<Bitmap>,
    movable: bool,
}

pub(super) struct Painter {
    letters: Letters,
    pictures: HashMap<(u32, i32), Rc<Vec<Pixel>>>,
    sweeps: HashMap<i32, Rc<Sweep>>,
    panel: Option<Kept>,
    center: Option<Kept>,
}

fn without_time(cell: &Cell) -> Cell {
    Cell {
        // Whether a second key fits is decided apart for running timers.
        left: cell.left.map(|_| 0),
        warning: false,
        ..cell.clone()
    }
}

impl Painter {
    pub(super) fn new() -> Result<Self, String> {
        Ok(Self {
            letters: Letters::new()?,
            pictures: HashMap::new(),
            sweeps: HashMap::new(),
            panel: None,
            center: None,
        })
    }

    pub(super) fn chosen_faces(&mut self) -> (String, String) {
        self.letters.chosen_faces()
    }

    #[cfg(test)]
    pub(super) fn letters(&mut self) -> &mut Letters {
        &mut self.letters
    }

    #[cfg(test)]
    pub(super) fn forget(&mut self) {
        self.panel = None;
        self.center = None;
    }

    /// The whole panel, or `None` when it looks as it did before.
    pub(super) fn panel(
        &mut self,
        layout: &Layout,
        cells: &[Cell],
        flash: bool,
        movable: bool,
    ) -> Result<Option<Bitmap>, String> {
        let metrics = Metrics::new(&layout.look, layout.per_row, layout.scale);
        let fixed: Vec<Cell> = cells.iter().map(without_time).collect();
        let mut kept = match self.panel.take() {
            Some(kept) if kept.layout == *layout && kept.fixed == fixed => kept,
            _ => {
                let name = layout.look.show_name.then_some(layout.name.as_str());
                let name_width = name.map(|name| self.letters.width(name, look::NAME_EM));
                let (width, height) = metrics.size(cells.len(), name_width);
                let mut canvas = Canvas::new(width, height);
                if let Some(name) = name {
                    let top = metrics.pad + metrics.name_row / 2 - 9;
                    let whole = Window {
                        left: i32::MIN,
                        top: i32::MIN,
                        right: i32::MAX,
                        bottom: i32::MAX,
                    };
                    self.write(
                        &mut canvas,
                        (metrics.pad + 5, top),
                        (name, look::NAME_EM),
                        whole,
                        look::NAME,
                    )?;
                }
                Kept {
                    fonts: Fonts::new(
                        &mut self.letters,
                        cells,
                        &layout.look,
                        metrics.icon,
                        layout.scale,
                        true,
                    )?,
                    layout: layout.clone(),
                    fixed,
                    shown: Vec::new(),
                    canvas,
                    finished: None,
                    movable,
                }
            }
        };
        if std::mem::replace(&mut kept.movable, movable) != movable {
            kept.finished = None;
        }
        let mut changed = Vec::new();
        for (index, cell) in cells.iter().enumerate() {
            let shown = Shown::new(cell, &layout.look, flash);
            if kept.shown.get(index) == Some(&shown) {
                continue;
            }
            self.icon(
                &mut kept.canvas,
                metrics.cell(index),
                metrics.icon,
                cell,
                layout,
                &kept.fonts,
                flash,
            )?;
            if index < kept.shown.len() {
                kept.shown[index] = shown;
            } else {
                kept.shown.push(shown);
            }
            changed.push(metrics.cell(index));
        }
        let background = layout.look.background;
        let behind = (background > 0 || movable).then(|| Behind {
            opacity: f64::from(background) / 100.0,
            movable,
        });
        let bitmap = if let Some(finished) = &mut kept.finished {
            // Nothing of an icon reaches beyond it.
            let icon = (metrics.icon, metrics.icon);
            for place in &changed {
                kept.canvas.finish(*place, icon, behind, finished);
            }
            (!changed.is_empty()).then(|| finished.clone())
        } else {
            let finished = kept.canvas.bitmap(behind);
            kept.finished = Some(finished.clone());
            Some(finished)
        };
        self.panel = Some(kept);
        Ok(bitmap)
    }

    /// The large countdown: one icon without its keys.
    pub(super) fn center(
        &mut self,
        layout: &Layout,
        cell: &Cell,
        flash: bool,
    ) -> Result<Option<Bitmap>, String> {
        let icon = look::icon_pixels(layout.look.icon, layout.scale);
        let cells = std::slice::from_ref(cell);
        let fixed = vec![without_time(cell)];
        let shown = vec![Shown::new(cell, &layout.look, flash)];
        let mut kept = match self.center.take() {
            Some(kept) if kept.layout == *layout && kept.fixed == fixed => kept,
            _ => Kept {
                fonts: Fonts::new(
                    &mut self.letters,
                    cells,
                    &layout.look,
                    icon,
                    layout.scale,
                    false,
                )?,
                layout: layout.clone(),
                fixed,
                shown: Vec::new(),
                canvas: Canvas::new(icon, icon),
                finished: None,
                movable: false,
            },
        };
        let changed = kept.shown != shown;
        if changed {
            self.icon(
                &mut kept.canvas,
                (0, 0),
                icon,
                cell,
                layout,
                &kept.fonts,
                flash,
            )?;
            kept.shown = shown;
        }
        let bitmap = changed.then(|| kept.canvas.bitmap(None));
        self.center = Some(kept);
        Ok(bitmap)
    }

    #[allow(clippy::too_many_arguments)]
    fn icon(
        &mut self,
        canvas: &mut Canvas,
        (left, top): (i32, i32),
        side: i32,
        cell: &Cell,
        layout: &Layout,
        fonts: &Fonts,
        flash: bool,
    ) -> Result<(), String> {
        let look = &layout.look;
        let picture = self.picture(cell.skill, side);
        for (y, row) in picture.chunks_exact(side as usize).enumerate() {
            canvas.row(left, top + y as i32, side).copy_from_slice(row);
        }
        let mut fill = |color: Rgb, alpha: f32| {
            for y in 0..side {
                for pixel in canvas.row(left, top + y, side) {
                    atop(pixel, color, alpha);
                }
            }
        };
        match cell.left {
            None => fill([0, 0, 0], look::IDLE_ALPHA),
            Some(left_over) => {
                if cell.warning && flash {
                    fill(look::FLASH, look::FLASH_ALPHA);
                }
                // In steps, so that a picture depends on nothing but them.
                let share = f64::from(steps(left_over, cell.total)) / STEPS;
                match look.effect {
                    Effect::Radial => self.sweep(canvas, (left, top), side, 1.0 - share),
                    Effect::Bar => bar(canvas, (left, top), side, share, layout.scale),
                    Effect::None => {}
                }
            }
        }

        let margin = look::text_margin(side);
        let mut texts = Vec::new();
        if fonts.keys {
            let keys = key_boxes(&mut self.letters, side, cell, look, layout.scale, fonts)?;
            texts.extend(keys.into_iter().map(|key| {
                let color = if key.second {
                    look::SECOND_KEY
                } else {
                    look::FIRST_KEY
                };
                (key, color)
            }));
        }
        if let Some(left_over) = cell.left.filter(|_| look.show_timer) {
            let timer = timer_box(&mut self.letters, side, look, left_over, fonts.timer)?;
            texts.push((timer, look::TIMER));
        }
        for (text, color) in texts {
            // Text that does not fit is cut off instead of reaching over.
            let window = Window {
                left: margin - text.left,
                top: margin - text.top,
                right: side - margin - text.left,
                bottom: side - margin - text.top,
            };
            self.write(
                canvas,
                (left + text.left, top + text.top),
                (&text.text, text.em),
                window,
                color,
            )?;
        }
        Ok(())
    }

    fn write(
        &mut self,
        canvas: &mut Canvas,
        (left, top): (i32, i32),
        (text, em): (&str, i32),
        window: Window,
        color: Rgb,
    ) -> Result<(), String> {
        use super::letters::MARGIN;
        let stamp = self.letters.stamp(text, em, window)?;
        for y in 0..stamp.height {
            let to_y = top + y - MARGIN;
            if !(0..canvas.height).contains(&to_y) {
                continue;
            }
            for x in 0..stamp.width {
                let to_x = left + x - MARGIN;
                if !(0..canvas.width).contains(&to_x) {
                    continue;
                }
                let at = (y * stamp.width + x) as usize;
                let (shadow, ink) = (stamp.shadow[at], stamp.text[at]);
                if shadow > 0.0 {
                    over(canvas.at(to_x, to_y), [0, 0, 0], shadow);
                }
                if ink > 0 {
                    over(canvas.at(to_x, to_y), color, f32::from(ink) / 255.0);
                }
            }
        }
        Ok(())
    }

    /// Darkens what has passed, clockwise from the top.
    fn sweep(&mut self, canvas: &mut Canvas, (left, top): (i32, i32), side: i32, done: f64) {
        if done <= 0.0 {
            return;
        }
        if self.sweeps.len() >= CACHED_SIZES {
            self.sweeps.clear();
        }
        let sweep = self
            .sweeps
            .entry(side)
            .or_insert_with(|| Rc::new(Sweep::new(side)))
            .clone();
        let limit = (done.min(1.0) * std::f64::consts::TAU) as f32;
        let side = side as usize;
        for y in 0..side {
            let row = canvas.row(left, top + y as i32, side as i32);
            for (x, pixel) in row.iter_mut().enumerate() {
                let at = y * side + x;
                let hits: u32 = sweep.angles[at]
                    .iter()
                    .map(|angle| u32::from(*angle <= limit))
                    .sum();
                if hits > 0 {
                    let share = hits as f32 / 16.0 * sweep.corners[at];
                    atop(pixel, [0, 0, 0], look::SWEEP_ALPHA * share);
                }
            }
        }
    }

    fn picture(&mut self, skill: u32, side: i32) -> Rc<Vec<Pixel>> {
        let known = catalog::icon(skill).is_some();
        let key = (if known { skill } else { 0 }, side);
        if let Some(picture) = self.pictures.get(&key) {
            return picture.clone();
        }
        // A panel has one icon size; another one means the window changed.
        if self
            .pictures
            .keys()
            .filter(|(_, kept)| *kept != side)
            .count()
            > 200
        {
            self.pictures.retain(|(_, kept), _| *kept == side);
        }
        let picture = Rc::new(shrink(skill, side));
        self.pictures.insert(key, picture.clone());
        picture
    }
}

/// A bar near the lower edge with the share that is left.
fn bar(canvas: &mut Canvas, (left, top): (i32, i32), side: i32, share: f64, scale: f64) {
    let scaled = |value: f64| look::round(value * scale.min(1.0)).max(2);
    let (pad, height) = (scaled(look::BAR_PAD), scaled(look::BAR_HEIGHT));
    let width = side - pad * 2;
    let filled = look::round(f64::from(width) * share.clamp(0.0, 1.0));
    let (left, top) = (left + pad, top + side - pad - height);
    for x in -1..=width {
        for y in -1..=height {
            let (side_edge, flat_edge) = (x < 0 || x == width, y < 0 || y == height);
            if side_edge != flat_edge {
                atop(
                    canvas.at(left + x, top + y),
                    look::BAR_EDGE,
                    look::BAR_EDGE_ALPHA,
                );
            }
        }
    }
    for y in 0..height {
        let end_row = height > 2 && (y == 0 || y == height - 1);
        for x in 0..width {
            let corner = |is_end: bool| {
                if end_row && is_end {
                    look::BAR_CORNER
                } else {
                    1.0
                }
            };
            let pixel = canvas.at(left + x, top + y);
            if x < filled {
                let along = f64::from(x) / f64::from(width);
                let mut color = look::BAR_LEFT;
                for (value, end) in color.iter_mut().zip(look::BAR_RIGHT) {
                    let start = f64::from(*value);
                    *value = (start + (f64::from(end) - start) * along) as u8;
                }
                atop(pixel, color, corner(x == 0 || x == filled - 1));
            } else {
                atop(
                    pixel,
                    [0, 0, 0],
                    look::BAR_TRACK_ALPHA * corner(x == width - 1),
                );
            }
        }
    }
}

/// Lies under everything already painted.
#[derive(Clone, Copy)]
struct Behind {
    opacity: f64,
    movable: bool,
}

impl Behind {
    fn show(self, pixel: &mut Pixel, (x, y): (i32, i32), (width, height): (i32, i32)) {
        let Self { opacity, movable } = self;
        let shape = rounded(x, y, width, height, look::RADIUS);
        let coverage = shape.coverage;
        if coverage <= 0.0 {
            return;
        }
        let flat = y == 0 || y == height - 1;
        let edge = flat
            || x == 0
            || x == width - 1
            || shape
                .corner
                .is_some_and(|distance| distance > look::RADIUS - 1.0);
        if !movable {
            if edge {
                under(pixel, look::BORDER, look::BORDER_SHARE * opacity * coverage);
            }
            under(pixel, look::BACKGROUND, opacity * coverage);
        } else if edge {
            let along = if flat { x } else { y };
            let (color, alpha) = if shape.corner.is_some() || along % 3 == 2 {
                (look::FREE_DOT, look::FREE_DOT_ALPHA)
            } else {
                (look::FREE_GAP, look::FREE_GAP_ALPHA)
            };
            under(pixel, color, alpha * coverage);
            if opacity > 0.0 {
                under(pixel, look::BACKGROUND, opacity * coverage);
            }
        } else {
            let color = if opacity > look::FREE_BACKGROUND_ALPHA {
                look::BACKGROUND
            } else {
                look::FREE_BACKGROUND
            };
            under(
                pixel,
                color,
                opacity.max(look::FREE_BACKGROUND_ALPHA) * coverage,
            );
        }
    }
}

/// A picture at the wanted size: bicubic (a = -0.5), with a kernel that widens
/// as the picture shrinks.
fn shrink(skill: u32, side: i32) -> Vec<Pixel> {
    let picture = catalog::icon(skill)
        .and_then(|bytes| image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok())
        .map(|picture| picture.to_rgba8());
    // A skill of a later version: a plain grey square.
    let Some(picture) = picture else {
        return vec![[90.0, 90.0, 90.0, 255.0]; (side * side) as usize];
    };
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let source: Vec<Pixel> = picture
        .pixels()
        .map(|pixel| {
            let [red, green, blue, alpha] = pixel.0.map(f32::from);
            let premultiplied = |value: f32| (value * alpha / 255.0).round_ties_even();
            [
                premultiplied(blue),
                premultiplied(green),
                premultiplied(red),
                alpha,
            ]
        })
        .collect();
    let side = side as usize;
    let across = weights(width, side);
    let mut narrow = vec![[0.0; 4]; side * height];
    for y in 0..height {
        for (x, taps) in across.iter().enumerate() {
            narrow[y * side + x] = sample(taps, |at| source[y * width + at]);
        }
    }
    let down = weights(height, side);
    let mut result = vec![[0.0; 4]; side * side];
    for (y, taps) in down.iter().enumerate() {
        for x in 0..side {
            result[y * side + x] = sample(taps, |at| narrow[at * side + x]);
        }
    }
    result
}

fn sample(taps: &[(usize, f32)], pixel: impl Fn(usize) -> Pixel) -> Pixel {
    let mut sum = [0.0f32; 4];
    for (at, weight) in taps {
        for (value, part) in sum.iter_mut().zip(pixel(*at)) {
            *value += part * weight;
        }
    }
    sum.map(|value| value.clamp(0.0, 255.0))
}

/// Which source pixels make each target pixel, and how much of them.
fn weights(source: usize, target: usize) -> Vec<Vec<(usize, f32)>> {
    let cubic = |distance: f64| {
        let t = distance.abs();
        if t < 1.0 {
            1.5 * t * t * t - 2.5 * t * t + 1.0
        } else if t < 2.0 {
            -0.5 * t * t * t + 2.5 * t * t - 4.0 * t + 2.0
        } else {
            0.0
        }
    };
    let ratio = source as f64 / target as f64;
    let reach = ratio.max(1.0);
    (0..target)
        .map(|at| {
            let center = (at as f64 + 0.5) * ratio;
            let first = (center - 2.0 * reach).floor() as i64;
            let last = (center + 2.0 * reach).ceil() as i64;
            let taps: Vec<(usize, f64)> = (first..=last)
                .map(|tap| {
                    let weight = cubic((tap as f64 + 0.5 - center) / reach);
                    (tap.clamp(0, source as i64 - 1) as usize, weight)
                })
                .filter(|(_, weight)| *weight != 0.0)
                .collect();
            let total: f64 = taps.iter().map(|(_, weight)| weight).sum();
            taps.into_iter()
                .map(|(tap, weight)| (tap, (weight / total) as f32))
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::byte;

    #[test]
    fn bytes_are_rounded_like_the_slow_way() {
        for step in -40..=2_100 {
            let value = step as f32 / 8.0;
            assert_eq!(byte(value), value.round_ties_even() as u8, "{value}");
        }
        assert_eq!(byte(255.0 + 1.0e-4), 255);
    }
}

//! Text of the panel: bitmap digits and Latin letters, outlined Chinese, and
//! the soft shadow behind both.

use super::look;
use crate::capabilities::game_overlay::paint::Surface;
use crate::capabilities::game_overlay::text::{pitch, Calibrated, TextEngine};
use std::collections::HashMap;
use std::rc::Rc;

/// Below the smallest bitmap size, text is drawn this large and shrunk.
const SMALLEST_BITMAP: i32 = 13;
const LARGE: i32 = 24;
/// Reach of the shadow, and room for strokes that leave their box.
const BLUR: usize = 4;
pub(super) const MARGIN: i32 = 10;
/// More different texts than any panel shows at once.
const CACHED_TEXTS: usize = 600;

/// Arrows are wide characters that only take half the room.
fn is_arrow(character: char) -> bool {
    ('\u{2190}'..'\u{2200}').contains(&character)
}

fn is_outlined(character: char) -> bool {
    character >= '\u{2190}'
}

/// A rectangle relative to the box of a text, whose size is not included.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Window {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Coverage of a text and of its shadow, `MARGIN` larger than its box on
/// every side.
pub(super) struct Stamp {
    pub width: i32,
    pub height: i32,
    pub text: Vec<u8>,
    /// Already moved one pixel to the lower right; 0 to 1.
    pub shadow: Vec<f32>,
}

pub(super) struct Letters {
    engine: TextEngine,
    extents: HashMap<(char, i32), (i32, i32)>,
    inks: HashMap<i32, (i32, i32)>,
    stamps: HashMap<(String, i32, Window), Rc<Stamp>>,
}

struct Mask {
    width: i32,
    height: i32,
    coverage: Vec<u8>,
}

impl Letters {
    pub(super) fn new() -> Result<Self, String> {
        Ok(Self {
            engine: TextEngine::new()?,
            extents: HashMap::new(),
            inks: HashMap::new(),
            stamps: HashMap::new(),
        })
    }

    pub(super) fn chosen_faces(&mut self) -> (String, String) {
        self.engine.chosen_faces()
    }

    fn extent(&mut self, character: char, em: i32) -> (i32, i32) {
        *self
            .extents
            .entry((character, em))
            .or_insert_with(|| self.engine.digit_extent(character, em, true))
    }

    fn advance(&mut self, character: char, em: i32) -> f64 {
        if is_arrow(character) {
            f64::from(em) / 2.0
        } else if is_outlined(character) {
            pitch(em, true)
        } else {
            f64::from(self.extent(character, em).0)
        }
    }

    pub(super) fn width(&mut self, text: &str, em: i32) -> i32 {
        if em < SMALLEST_BITMAP {
            return shrunk(self.width(text, LARGE), em);
        }
        let width: f64 = text
            .chars()
            .map(|character| self.advance(character, em))
            .sum();
        (width - 0.01).ceil() as i32
    }

    pub(super) fn height(&mut self, em: i32) -> i32 {
        if em < SMALLEST_BITMAP {
            return shrunk(self.height(LARGE), em);
        }
        self.extent('0', em).1
    }

    /// First and last row the strokes really use: the box has empty rows.
    pub(super) fn ink(&mut self, em: i32) -> Result<(i32, i32), String> {
        if let Some(ink) = self.inks.get(&em) {
            return Ok(*ink);
        }
        let height = self.height(em);
        let mask = self.mask("F0M1", em)?;
        let rows: Vec<i32> = (0..mask.height)
            .filter(|row| {
                let start = (row * mask.width) as usize;
                mask.coverage[start..start + mask.width as usize]
                    .iter()
                    .any(|value| *value > 100)
            })
            .map(|row| row - MARGIN)
            .collect();
        let ink = match (rows.first(), rows.last()) {
            (Some(first), Some(last)) => (*first, last + 1),
            _ => (0, height),
        };
        self.inks.insert(em, ink);
        Ok(ink)
    }

    /// Only what lies inside `window` is drawn, shadow included.
    pub(super) fn stamp(
        &mut self,
        text: &str,
        em: i32,
        window: Window,
    ) -> Result<Rc<Stamp>, String> {
        let (width, height) = (self.width(text, em), self.height(em));
        // A window around everything is the same as any other such window.
        let window = Window {
            left: window.left.max(-MARGIN),
            top: window.top.max(-MARGIN),
            right: window.right.min(width + MARGIN),
            bottom: window.bottom.min(height + MARGIN),
        };
        let key = (text.to_string(), em, window);
        if let Some(stamp) = self.stamps.get(&key) {
            return Ok(stamp.clone());
        }
        let mut mask = self.mask(text, em)?;
        let inside = |x: i32, y: i32| {
            (window.left..window.right).contains(&(x - MARGIN))
                && (window.top..window.bottom).contains(&(y - MARGIN))
        };
        for y in 0..mask.height {
            for x in 0..mask.width {
                if !inside(x, y) {
                    mask.coverage[(y * mask.width + x) as usize] = 0;
                }
            }
        }
        let blurred = blur(&mask);
        let mut shadow = vec![0.0; blurred.len()];
        for y in 1..mask.height {
            for x in 1..mask.width {
                let value = blurred[((y - 1) * mask.width + x - 1) as usize];
                if value > 0.4 && inside(x, y) {
                    shadow[(y * mask.width + x) as usize] =
                        value as f32 / 255.0 * look::SHADOW_ALPHA;
                }
            }
        }
        let stamp = Rc::new(Stamp {
            width: mask.width,
            height: mask.height,
            text: mask.coverage,
            shadow,
        });
        if self.stamps.len() >= CACHED_TEXTS {
            self.stamps.clear();
        }
        self.stamps.insert(key, stamp.clone());
        Ok(stamp)
    }

    fn mask(&mut self, text: &str, em: i32) -> Result<Mask, String> {
        if em < SMALLEST_BITMAP {
            return self.shrunk_mask(text, em);
        }
        let width = self.width(text, em) + MARGIN * 2;
        let height = self.height(em) + MARGIN * 2;
        let (mut digits, mut outlines) = (Vec::new(), Vec::new());
        let mut x = f64::from(MARGIN);
        for character in text.chars() {
            if is_arrow(character) {
                outlines.push((character, x - f64::from(em) / 4.0));
            } else if is_outlined(character) {
                outlines.push((character, x));
            } else if character != ' ' {
                digits.push((character, (x + 0.01).floor() as i32));
            }
            x += self.advance(character, em);
        }
        let mut surface = Surface::new(width, height)?;
        let at = Calibrated {
            digit: em,
            cjk: em,
            cjk_top: MARGIN,
            digit_top: MARGIN,
        };
        self.engine
            .ink(&mut surface, &digits, &outlines, &at, true)?;
        let coverage = surface
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| pixel[1])
            .collect();
        Ok(Mask {
            width,
            height,
            coverage,
        })
    }

    /// Averages the area every small pixel covers of the large text.
    fn shrunk_mask(&mut self, text: &str, em: i32) -> Result<Mask, String> {
        let large = self.mask(text, LARGE)?;
        // Two pixels more than the box on the right and below, as measured.
        let (large_width, large_height) = (self.width(text, LARGE) + 4, self.height(LARGE) + 4);
        let width = self.width(text, em) + MARGIN * 2;
        let height = self.height(em) + MARGIN * 2;
        let ratio = f64::from(LARGE) / f64::from(em);
        let mut coverage = vec![0; (width * height) as usize];
        for y in 0..height - MARGIN {
            for x in 0..width - MARGIN {
                let (left, top) = (f64::from(x) * ratio, f64::from(y) * ratio);
                let (right, bottom) = (left + ratio, top + ratio);
                let mut total = 0.0;
                for v in top as i32..(bottom.ceil() as i32).min(large_height) {
                    for u in left as i32..(right.ceil() as i32).min(large_width) {
                        let across = f64::from(u + 1).min(right) - f64::from(u).max(left);
                        let down = f64::from(v + 1).min(bottom) - f64::from(v).max(top);
                        let at = (v + MARGIN) * large.width + u + MARGIN;
                        total += f64::from(large.coverage[at as usize]) * across * down;
                    }
                }
                let at = (y + MARGIN) * width + x + MARGIN;
                coverage[at as usize] = (total / (ratio * ratio) + 0.5).min(255.0) as u8;
            }
        }
        Ok(Mask {
            width,
            height,
            coverage,
        })
    }
}

fn shrunk(length: i32, em: i32) -> i32 {
    (f64::from(length) * f64::from(em) / f64::from(LARGE)).ceil() as i32
}

fn blur(mask: &Mask) -> Vec<f64> {
    let mut kernel = [0.0; BLUR * 2 + 1];
    for (at, weight) in kernel.iter_mut().enumerate() {
        let distance = at as f64 - BLUR as f64;
        *weight = (-distance * distance / (2.0 * look::SHADOW_SIGMA * look::SHADOW_SIGMA)).exp();
    }
    let total: f64 = kernel.iter().sum();
    let (width, height) = (mask.width as usize, mask.height as usize);
    let mut across = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let value = f64::from(mask.coverage[y * width + x]);
            if value == 0.0 {
                continue;
            }
            for (at, weight) in kernel.iter().enumerate() {
                let to = x + at;
                if to >= BLUR && to - BLUR < width {
                    across[y * width + to - BLUR] += value * weight / total;
                }
            }
        }
    }
    let mut blurred = vec![0.0; width * height];
    for y in 0..height {
        for x in 0..width {
            let value = across[y * width + x];
            if value == 0.0 {
                continue;
            }
            for (at, weight) in kernel.iter().enumerate() {
                let to = y + at;
                if to >= BLUR && to - BLUR < height {
                    blurred[(to - BLUR) * width + x] += value * weight / total;
                }
            }
        }
    }
    blurred
}

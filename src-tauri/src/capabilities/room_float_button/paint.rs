//! Renders the button into premultiplied bitmaps for `UpdateLayeredWindow`.
//! All artwork is embedded in the executable.

use super::model::Frame;
use crate::capabilities::game_overlay::paint::{blend, Bitmap, Rgb};
use image::RgbaImage;
use std::collections::HashMap;

const MOVE_FRAME: Rgb = [80, 200, 255];

pub(super) struct Artwork {
    sources: HashMap<(bool, Frame), RgbaImage>,
    scaled: HashMap<(bool, Frame), Bitmap>,
    scaled_size: i32,
}

impl Artwork {
    pub(super) fn load() -> Result<Self, String> {
        macro_rules! art {
            ($name:literal) => {
                include_bytes!(concat!("../../../resources/room-float-button/", $name)).as_slice()
            };
        }
        let files = [
            ((false, Frame::Normal), art!("normal.png")),
            ((false, Frame::Pressed), art!("pressed.png")),
            ((false, Frame::Hover), art!("hover.png")),
            ((true, Frame::Normal), art!("confirm-normal.png")),
            ((true, Frame::Pressed), art!("confirm-pressed.png")),
            ((true, Frame::Hover), art!("confirm-hover.png")),
        ];
        let sources = files
            .into_iter()
            .map(|(key, bytes)| {
                let mut art = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
                    .map_err(|error| format!("读取浮动按钮图案失败：{error}"))?
                    .to_rgba8();
                premultiply(&mut art);
                Ok((key, art))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            sources,
            scaled: HashMap::new(),
            scaled_size: 0,
        })
    }

    pub(super) fn button(
        &mut self,
        confirm: bool,
        frame: Frame,
        moving: bool,
        size: i32,
    ) -> Bitmap {
        if self.scaled_size != size {
            self.scaled.clear();
            self.scaled_size = size;
        }
        let key = (confirm, frame);
        let sources = &self.sources;
        let mut bitmap = self
            .scaled
            .entry(key)
            .or_insert_with(|| scale(&sources[&key], size))
            .clone();
        if moving {
            draw_move_frame(&mut bitmap);
        }
        bitmap
    }
}

fn premultiply(image: &mut RgbaImage) {
    for pixel in image.pixels_mut() {
        let alpha = u32::from(pixel.0[3]);
        for channel in &mut pixel.0[..3] {
            *channel = blend(u32::from(*channel), alpha);
        }
    }
}

fn scale(source: &RgbaImage, size: i32) -> Bitmap {
    let side = size.max(1) as u32;
    let scaled =
        image::imageops::resize(source, side, side, image::imageops::FilterType::CatmullRom);
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    for pixel in scaled.pixels() {
        let [red, green, blue, alpha] = pixel.0;
        // Fully transparent pixels let clicks through to the game. Keep the
        // rounded corners invisible but still part of the button.
        let alpha = alpha.max(1);
        pixels.extend([blue.min(alpha), green.min(alpha), red.min(alpha), alpha]);
    }
    Bitmap {
        width: size.max(1),
        height: size.max(1),
        pixels,
    }
}

/// Dashed outline that marks move mode: three widths on, one width off.
fn draw_move_frame(bitmap: &mut Bitmap) {
    let size = bitmap.width;
    let line = (size / 24).max(2);
    for y in 0..size {
        for x in 0..size {
            let along = if y < line {
                x
            } else if x >= size - line {
                size + y
            } else if y >= size - line {
                2 * size + (size - 1 - x)
            } else if x < line {
                3 * size + (size - 1 - y)
            } else {
                continue;
            };
            if along % (line * 4) < line * 3 {
                bitmap.set(x, y, MOVE_FRAME);
            }
        }
    }
}

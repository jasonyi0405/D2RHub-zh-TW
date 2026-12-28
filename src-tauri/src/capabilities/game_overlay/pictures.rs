//! Puts painted panels side by side in a picture, for tests that compare with
//! reference pictures or leave something to look at.

use super::paint::{Bitmap, Rgb};
use std::path::{Path, PathBuf};

pub(crate) struct Board {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}

impl Board {
    pub(crate) fn new(width: i32, height: i32, color: Rgb) -> Self {
        let pixels = color.repeat((width * height) as usize);
        Self {
            width,
            height,
            pixels,
        }
    }

    pub(crate) fn put(
        &mut self,
        left: i32,
        top: i32,
        x: i32,
        y: i32,
        pixel: [u8; 4],
        premultiplied: bool,
    ) {
        let at = (((top + y) * self.width + left + x) * 3) as usize;
        let alpha = u32::from(pixel[3]);
        for channel in 0..3 {
            let below = u32::from(self.pixels[at + channel]) * (255 - alpha) / 255;
            let ink = u32::from(pixel[channel]);
            let ink = if premultiplied {
                ink
            } else {
                ink * alpha / 255
            };
            self.pixels[at + channel] = (below + ink).min(255) as u8;
        }
    }

    pub(crate) fn bitmap(&mut self, left: i32, top: i32, bitmap: &Bitmap) {
        for y in 0..bitmap.height {
            for x in 0..bitmap.width {
                self.put(left, top, x, y, bitmap.rgba(x, y), true);
            }
        }
    }

    pub(crate) fn save(self, path: &Path) {
        image::RgbImage::from_raw(self.width as u32, self.height as u32, self.pixels)
            .unwrap()
            .save(path)
            .unwrap();
    }
}

/// A folder named by an environment variable.
pub(crate) fn folder(variable: &str) -> PathBuf {
    PathBuf::from(std::env::var(variable).unwrap_or_else(|_| panic!("{variable} is not set")))
}

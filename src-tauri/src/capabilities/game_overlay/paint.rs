//! Premultiplied bitmaps for `UpdateLayeredWindow` and the explanatory tip.

use super::Language;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW, GdiFlush,
    SelectObject, SetBkMode, SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DIB_RGB_COLORS, DRAW_TEXT_FORMAT, DT_CALCRECT, DT_EXTERNALLEADING, DT_LEFT, DT_NOPREFIX,
    FW_NORMAL, HBITMAP, HDC, HGDIOBJ, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

pub(crate) type Rgb = [u8; 3];

const TIP_BACKGROUND: Rgb = [12, 10, 8];
const TIP_BACKGROUND_ALPHA: u32 = 225;
const TIP_BORDER: Rgb = [120, 98, 60];
const TIP_TEXT: Rgb = [255, 240, 120];

/// Premultiplied BGRA rows from top to bottom.
#[derive(Clone)]
pub(crate) struct Bitmap {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

impl Bitmap {
    pub(crate) fn set(&mut self, x: i32, y: i32, [red, green, blue]: Rgb) {
        let at = ((y * self.width + x) * 4) as usize;
        self.pixels[at..at + 4].copy_from_slice(&[blue, green, red, 255]);
    }

    #[cfg(test)]
    pub(crate) fn rgba(&self, x: i32, y: i32) -> [u8; 4] {
        let at = ((y * self.width + x) * 4) as usize;
        let pixel = &self.pixels[at..at + 4];
        [pixel[2], pixel[1], pixel[0], pixel[3]]
    }
}

pub(crate) fn blend(value: u32, alpha: u32) -> u8 {
    ((value * alpha + 127) / 255) as u8
}

/// A device context with a selected 32-bit bitmap whose pixels are readable.
pub(crate) struct Surface {
    pub dc: HDC,
    pub width: i32,
    pub height: i32,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
    length: usize,
}

impl Surface {
    pub(crate) fn new(width: i32, height: i32) -> Result<Self, String> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return Err("CreateCompatibleDC".into());
            }
            let mut bits = std::ptr::null_mut();
            match CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bitmap) if !bits.is_null() => Ok(Self {
                    dc,
                    width,
                    height,
                    bitmap,
                    previous: SelectObject(dc, bitmap),
                    bits: bits.cast(),
                    length: (width * height * 4) as usize,
                }),
                _ => {
                    let _ = DeleteDC(dc);
                    Err("CreateDIBSection".into())
                }
            }
        }
    }

    pub(crate) fn pixels(&mut self) -> &mut [u8] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.length)
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            let _ = DeleteObject(self.bitmap);
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Moves, resizes and repaints a layered window in one step.
pub(crate) fn present(hwnd: HWND, left: i32, top: i32, bitmap: &Bitmap) -> Result<(), String> {
    let mut surface = Surface::new(bitmap.width, bitmap.height)?;
    surface.pixels().copy_from_slice(&bitmap.pixels);
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    unsafe {
        UpdateLayeredWindow(
            hwnd,
            None,
            Some(&POINT { x: left, y: top }),
            Some(&SIZE {
                cx: bitmap.width,
                cy: bitmap.height,
            }),
            surface.dc,
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        )
    }
    .map_err(|error| format!("UpdateLayeredWindow: {error}"))
}

pub(crate) fn tip(text: &str, language: Language, scale: f64) -> Result<Bitmap, String> {
    let pad = ((10.0 * scale) as i32).max(4);
    let font_height = (34.0 * scale).round().max(13.0) as i32;
    let mut text: Vec<u16> = text.encode_utf16().collect();
    let layout = DT_LEFT | DT_NOPREFIX | DT_EXTERNALLEADING;

    let mut area = RECT::default();
    with_font(&Surface::new(1, 1)?, language, font_height, |dc| {
        draw_text(dc, &mut text, &mut area, layout | DT_CALCRECT);
    });
    let (width, height) = (area.right + pad * 2, area.bottom + pad * 2);

    // White on black turns the grey-scale smoothing into plain coverage.
    let mut surface = Surface::new(width, height)?;
    let mut target = RECT {
        left: pad,
        top: pad,
        right: width - pad,
        bottom: height - pad,
    };
    with_font(&surface, language, font_height, |dc| unsafe {
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        SetBkMode(dc, TRANSPARENT);
        draw_text(dc, &mut text, &mut target, layout);
    });
    let mut pixels = Vec::with_capacity(surface.length);
    for ink in surface.pixels().as_chunks::<4>().0 {
        let coverage = u32::from(ink[0].max(ink[1]).max(ink[2]));
        let mix = |text: u8, background: u8| {
            blend(u32::from(text), coverage)
                + blend(
                    u32::from(blend(u32::from(background), TIP_BACKGROUND_ALPHA)),
                    255 - coverage,
                )
        };
        pixels.extend([
            mix(TIP_TEXT[2], TIP_BACKGROUND[2]),
            mix(TIP_TEXT[1], TIP_BACKGROUND[1]),
            mix(TIP_TEXT[0], TIP_BACKGROUND[0]),
            (coverage as u8).saturating_add(blend(TIP_BACKGROUND_ALPHA, 255 - coverage)),
        ]);
    }
    let mut bitmap = Bitmap {
        width,
        height,
        pixels,
    };
    for x in 0..width {
        bitmap.set(x, 0, TIP_BORDER);
        bitmap.set(x, height - 1, TIP_BORDER);
    }
    for y in 0..height {
        bitmap.set(0, y, TIP_BORDER);
        bitmap.set(width - 1, y, TIP_BORDER);
    }
    Ok(bitmap)
}

fn draw_text(dc: HDC, text: &mut [u16], area: &mut RECT, format: DRAW_TEXT_FORMAT) {
    unsafe {
        DrawTextW(dc, text, area, format);
    }
}

fn with_font(surface: &Surface, language: Language, height: i32, draw: impl FnOnce(HDC)) {
    let face = match language {
        Language::Traditional => w!("Microsoft JhengHei UI"),
        Language::Simplified => w!("Microsoft YaHei UI"),
        Language::English => w!("Segoe UI"),
    };
    unsafe {
        let font = CreateFontW(
            -height,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            u32::from(DEFAULT_CHARSET.0),
            u32::from(OUT_DEFAULT_PRECIS.0),
            u32::from(CLIP_DEFAULT_PRECIS.0),
            u32::from(ANTIALIASED_QUALITY.0),
            0,
            face,
        );
        let previous = SelectObject(surface.dc, font);
        draw(surface.dc);
        SelectObject(surface.dc, previous);
        let _ = DeleteObject(font);
    }
}

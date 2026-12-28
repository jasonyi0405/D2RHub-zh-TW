//! Draws one piece of text at a time into a coverage mask.
//!
//! The calibrated look of the Terror Zone bar and the skill timers mixes two
//! engines: GDI's bitmap font for digits and Latin letters, DirectWrite
//! outlines with fractional positions for Chinese. Any other font is drawn by
//! DirectWrite with its own metrics.

use super::paint::{Bitmap, Rgb, Surface};
use std::collections::HashMap;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{BOOL, COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
    D2D1_DRAW_TEXT_OPTIONS_NO_SNAP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat,
    IDWriteTextLayout, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_LINE_METRICS,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PIXEL_GEOMETRY_FLAT, DWRITE_RENDERING_MODE_OUTLINE,
    DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetTextExtentPoint32W, GetTextFaceW, SelectObject, SetBkMode,
    SetTextColor, TextOutW, DEFAULT_CHARSET, HFONT, NONANTIALIASED_QUALITY, TRANSPARENT,
};

const DIGIT_FACE: PCWSTR = w!("MS Sans Serif");
const CJK_FACE: &str = "PMingLiU";
const LOCALE: PCWSTR = w!("zh-TW");
/// Tall enough for every script, so a row keeps its height as names change.
const METRICS_SAMPLE: &str = "國Ag★";

/// Chinese characters and the star, which only the outline font has.
fn is_outlined(character: char) -> bool {
    character >= '\u{2500}'
}

/// Text without any Chinese is aligned like the digits. The star alone does
/// not make it Chinese.
pub(crate) fn is_chinese(text: &str) -> bool {
    text.chars().any(|character| character >= '\u{2E80}')
}

/// Em heights and origins of one calibrated piece.
#[derive(Clone, Copy)]
pub(crate) struct Calibrated {
    pub digit: i32,
    pub cjk: i32,
    pub cjk_top: i32,
    pub digit_top: i32,
}

/// Width of one Chinese character. Bold ones are a little wider than high.
pub(crate) fn pitch(em: i32, bold: bool) -> f64 {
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Line {
    pub height: f64,
    pub baseline: f64,
}

pub(crate) struct TextEngine {
    dwrite: IDWriteFactory,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    digits: HashMap<(i32, bool), HFONT>,
    advances: HashMap<(i32, bool, char), (i32, i32)>,
    formats: HashMap<(String, i32, bool), IDWriteTextFormat>,
    ruler: Surface,
}

impl Drop for TextEngine {
    fn drop(&mut self) {
        for font in self.digits.values() {
            let _ = unsafe { DeleteObject(*font) };
        }
    }
}

fn failed(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |error| format!("{what}: {error}")
}

impl TextEngine {
    pub(crate) fn new() -> Result<Self, String> {
        unsafe {
            let direct2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                .map_err(failed("D2D1CreateFactory"))?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(failed("DWriteCreateFactory"))?;
            let target = direct2d
                .CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                    r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                })
                .map_err(failed("CreateDCRenderTarget"))?;
            let white = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            };
            let brush = target
                .CreateSolidColorBrush(&white, None)
                .map_err(failed("CreateSolidColorBrush"))?;
            let params = dwrite
                .CreateCustomRenderingParams(
                    1.0,
                    0.0,
                    0.0,
                    DWRITE_PIXEL_GEOMETRY_FLAT,
                    DWRITE_RENDERING_MODE_OUTLINE,
                )
                .map_err(failed("CreateCustomRenderingParams"))?;
            target.SetTextRenderingParams(&params);
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Self {
                dwrite,
                target,
                brush,
                digits: HashMap::new(),
                advances: HashMap::new(),
                formats: HashMap::new(),
                ruler: Surface::new(1, 1)?,
            })
        }
    }

    fn digit_font(&mut self, em: i32, bold: bool) -> HFONT {
        *self.digits.entry((em, bold)).or_insert_with(|| unsafe {
            CreateFontW(
                -em,
                0,
                0,
                0,
                weight(bold),
                0,
                0,
                0,
                u32::from(DEFAULT_CHARSET.0),
                0,
                0,
                u32::from(NONANTIALIASED_QUALITY.0),
                0,
                DIGIT_FACE,
            )
        })
    }

    fn format(&mut self, face: &str, em: i32, bold: bool) -> Result<IDWriteTextFormat, String> {
        let key = (face.to_string(), em, bold);
        if let Some(format) = self.formats.get(&key) {
            return Ok(format.clone());
        }
        let format = unsafe {
            let format = self
                .dwrite
                .CreateTextFormat(
                    &HSTRING::from(face),
                    None,
                    DWRITE_FONT_WEIGHT(weight(bold)),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    em as f32,
                    LOCALE,
                )
                .map_err(failed("CreateTextFormat"))?;
            format
                .SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)
                .map_err(failed("SetWordWrapping"))?;
            format
        };
        self.formats.insert(key, format.clone());
        Ok(format)
    }

    fn advance(&mut self, character: char, at: &Calibrated, bold: bool) -> f64 {
        if is_outlined(character) {
            return pitch(at.cjk, bold);
        }
        f64::from(self.digit_extent(character, at.digit, bold).0)
    }

    /// Width and height of a character of the bitmap font.
    pub(crate) fn digit_extent(&mut self, character: char, em: i32, bold: bool) -> (i32, i32) {
        let key = (em, bold, character);
        if let Some(extent) = self.advances.get(&key) {
            return *extent;
        }
        let font = self.digit_font(em, bold);
        let mut extent = SIZE::default();
        unsafe {
            let previous = SelectObject(self.ruler.dc, font);
            let _ = GetTextExtentPoint32W(self.ruler.dc, &utf16(character), &mut extent);
            SelectObject(self.ruler.dc, previous);
        }
        self.advances.insert(key, (extent.cx, extent.cy));
        (extent.cx, extent.cy)
    }

    pub(crate) fn measure(&mut self, text: &str, at: &Calibrated, bold: bool) -> f64 {
        text.chars()
            .map(|character| self.advance(character, at, bold))
            .sum()
    }

    /// Digits sit on whole pixels, Chinese characters keep their fractions.
    pub(crate) fn draw(
        &mut self,
        canvas: &mut Bitmap,
        left: f64,
        text: &str,
        at: &Calibrated,
        bold: bool,
        color: Rgb,
    ) -> Result<(), String> {
        let mut surface = Surface::new(canvas.width, canvas.height)?;
        let (mut digits, mut outlines) = (Vec::new(), Vec::new());
        let mut x = left;
        for character in text.chars() {
            if is_outlined(character) {
                outlines.push((character, x));
            } else if character != ' ' {
                digits.push((character, (x + 0.5).floor() as i32));
            }
            x += self.advance(character, at, bold);
        }
        self.ink(&mut surface, &digits, &outlines, at, bold)?;
        stamp(canvas, &mut surface, color);
        Ok(())
    }

    /// Puts white characters on a black surface: bitmap ones on whole pixels,
    /// outlined ones wherever they belong.
    pub(crate) fn ink(
        &mut self,
        surface: &mut Surface,
        digits: &[(char, i32)],
        outlines: &[(char, f64)],
        at: &Calibrated,
        bold: bool,
    ) -> Result<(), String> {
        let font = self.digit_font(at.digit, bold);
        unsafe {
            SetTextColor(surface.dc, COLORREF(0x00FF_FFFF));
            SetBkMode(surface.dc, TRANSPARENT);
            let previous = SelectObject(surface.dc, font);
            for (character, x) in digits {
                let _ = TextOutW(surface.dc, *x, at.digit_top, &utf16(*character));
            }
            SelectObject(surface.dc, previous);
        }

        let format = self.format(CJK_FACE, at.cjk, bold)?;
        self.outline(surface, |target, brush| {
            for (character, x) in outlines {
                let area = D2D_RECT_F {
                    left: *x as f32,
                    top: at.cjk_top as f32,
                    right: *x as f32 + (at.cjk * 3) as f32,
                    bottom: 4096.0,
                };
                unsafe {
                    target.DrawText(
                        &utf16(*character),
                        &format,
                        &area,
                        brush,
                        D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
            }
        })
    }

    fn layout(
        &mut self,
        text: &str,
        face: &str,
        em: i32,
        bold: bool,
    ) -> Result<IDWriteTextLayout, String> {
        let format = self.format(face, em, bold)?;
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            self.dwrite
                .CreateTextLayout(&text, &format, 16_384.0, 4_096.0)
        }
        .map_err(failed("CreateTextLayout"))
    }

    pub(crate) fn measure_font(
        &mut self,
        text: &str,
        face: &str,
        em: i32,
        bold: bool,
    ) -> Result<f64, String> {
        let layout = self.layout(text, face, em, bold)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe { layout.GetMetrics(&mut metrics) }.map_err(failed("GetMetrics"))?;
        Ok(f64::from(metrics.widthIncludingTrailingWhitespace))
    }

    pub(crate) fn line(&mut self, face: &str, em: i32, bold: bool) -> Result<Line, String> {
        let layout = self.layout(METRICS_SAMPLE, face, em, bold)?;
        first_line(&layout)
    }

    pub(crate) fn draw_font(
        &mut self,
        canvas: &mut Bitmap,
        (left, baseline): (f64, f64),
        text: &str,
        (face, em, bold): (&str, i32, bool),
        color: Rgb,
    ) -> Result<(), String> {
        let layout = self.layout(text, face, em, bold)?;
        let line = first_line(&layout)?;
        let mut surface = Surface::new(canvas.width, canvas.height)?;
        let origin = D2D_POINT_2F {
            x: left as f32,
            y: (baseline - line.baseline) as f32,
        };
        self.outline(&mut surface, |target, brush| unsafe {
            target.DrawTextLayout(origin, &layout, brush, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
        })?;
        stamp(canvas, &mut surface, color);
        Ok(())
    }

    fn outline(
        &self,
        surface: &mut Surface,
        draw: impl FnOnce(&ID2D1DCRenderTarget, &ID2D1SolidColorBrush),
    ) -> Result<(), String> {
        surface.pixels(); // flushes what GDI still has to draw
        let area = RECT {
            left: 0,
            top: 0,
            right: surface.width,
            bottom: surface.height,
        };
        unsafe {
            self.target
                .BindDC(surface.dc, &area)
                .map_err(failed("BindDC"))?;
            self.target.BeginDraw();
            draw(&self.target, &self.brush);
            self.target.EndDraw(None, None).map_err(failed("EndDraw"))
        }
    }

    /// Names of the fonts Windows really chose, for the log.
    pub(crate) fn chosen_faces(&mut self) -> (String, String) {
        let font = self.digit_font(29, true);
        let digits = unsafe {
            let previous = SelectObject(self.ruler.dc, font);
            let mut name = [0u16; 64];
            let length = GetTextFaceW(self.ruler.dc, Some(&mut name));
            SelectObject(self.ruler.dc, previous);
            String::from_utf16_lossy(&name[..(length.max(1) - 1) as usize])
        };
        let cjk = if self.has_font(CJK_FACE) {
            CJK_FACE.to_string()
        } else {
            format!("找不到 {CJK_FACE}，由 Windows 代替")
        };
        (digits, cjk)
    }

    pub(crate) fn has_font(&self, family: &str) -> bool {
        let Ok(fonts) = system_fonts(&self.dwrite) else {
            return false;
        };
        let (mut index, mut exists) = (0, BOOL::default());
        unsafe { fonts.FindFamilyName(&HSTRING::from(family), &mut index, &mut exists) }.is_ok()
            && exists.as_bool()
    }
}

fn weight(bold: bool) -> i32 {
    if bold {
        700
    } else {
        400
    }
}

fn utf16(character: char) -> Vec<u16> {
    let mut buffer = [0u16; 2];
    character.encode_utf16(&mut buffer).to_vec()
}

fn first_line(layout: &IDWriteTextLayout) -> Result<Line, String> {
    let mut lines = [DWRITE_LINE_METRICS::default(); 2];
    let mut count = 0;
    unsafe { layout.GetLineMetrics(Some(&mut lines), &mut count) }
        .map_err(failed("GetLineMetrics"))?;
    Ok(Line {
        height: f64::from(lines[0].height),
        baseline: f64::from(lines[0].baseline),
    })
}

/// The surface holds white text on black, which is plain coverage.
fn stamp(canvas: &mut Bitmap, surface: &mut Surface, color: Rgb) {
    let [red, green, blue] = color.map(u32::from);
    let ink = surface.pixels().as_chunks::<4>().0;
    let pixels = canvas.pixels.as_chunks_mut::<4>().0;
    for (pixel, ink) in pixels.iter_mut().zip(ink) {
        let coverage = u32::from(ink[1]);
        if coverage != 0 {
            let part = |channel: u32| (channel * coverage / 255) as u8;
            *pixel = [part(blue), part(green), part(red), coverage as u8];
        }
    }
}

fn system_fonts(dwrite: &IDWriteFactory) -> Result<IDWriteFontCollection, String> {
    let mut fonts = None;
    unsafe { dwrite.GetSystemFontCollection(&mut fonts, false) }
        .map_err(failed("GetSystemFontCollection"))?;
    fonts.ok_or_else(|| "GetSystemFontCollection".to_string())
}

/// An installed font family: the name to store, and the one to show.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub(crate) struct FontChoice {
    pub label: String,
    pub family: String,
}

/// Installed fonts, named in the interface language where they have such a
/// name.
pub(crate) fn installed_fonts(language: &str) -> Result<Vec<FontChoice>, String> {
    let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
        .map_err(failed("DWriteCreateFactory"))?;
    let fonts = system_fonts(&dwrite)?;
    let mut choices = Vec::new();
    for index in 0..unsafe { fonts.GetFontFamilyCount() } {
        let names = unsafe {
            fonts
                .GetFontFamily(index)
                .and_then(|family| family.GetFamilyNames())
        };
        let Ok(names) = names else { continue };
        let name_in = |locale: &str| -> Option<String> {
            let (mut at, mut exists) = (0, BOOL::default());
            unsafe {
                names
                    .FindLocaleName(&HSTRING::from(locale), &mut at, &mut exists)
                    .ok()?;
                if !exists.as_bool() {
                    return None;
                }
                name_at(&names, at)
            }
        };
        let Some(family) = name_in("en-us").or_else(|| unsafe { name_at(&names, 0) }) else {
            continue;
        };
        // Names that start with @ are for vertical text.
        if family.starts_with('@') {
            continue;
        }
        choices.push(FontChoice {
            label: name_in(language).unwrap_or_else(|| family.clone()),
            family,
        });
    }
    choices.sort();
    choices.dedup_by(|a, b| a.family == b.family);
    Ok(choices)
}

unsafe fn name_at(
    names: &windows::Win32::Graphics::DirectWrite::IDWriteLocalizedStrings,
    index: u32,
) -> Option<String> {
    let length = names.GetStringLength(index).ok()?;
    let mut text = vec![0u16; length as usize + 1];
    names.GetString(index, &mut text).ok()?;
    Some(String::from_utf16_lossy(&text[..length as usize]))
}

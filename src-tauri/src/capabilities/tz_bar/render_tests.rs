use super::render::{Content, Entry, Look, Renderer};
use super::settings::Order;
use super::style::{self, Fit, Size};
use crate::capabilities::game_overlay::paint::Bitmap;
use crate::capabilities::game_overlay::Language::{self, English, Simplified, Traditional};
use std::path::{Path, PathBuf};

fn look() -> Look {
    Look {
        order: Order::from_code("rcn").unwrap(),
        show_current: true,
        vertical: false,
        align: 1.0,
        bold: true,
        font: None,
        time_color: style::TIME,
        current_color: style::CURRENT,
        next_color: style::NEXT,
        show_progress: true,
        progress_on_top: false,
        background_opacity: 0,
        movable: false,
    }
}

fn entry(label: &str, value: &str) -> Entry {
    Entry {
        label: label.to_string(),
        value: value.to_string(),
        blank: false,
    }
}

/// What every reference picture shows; only the countdown differs.
fn measured(time: &str, progress: f64) -> Content {
    Content {
        remaining: entry("剩餘時間", time),
        current: entry("目前", "★ 崔斯特姆, 大教堂 及其他 12 個"),
        next: entry("下一個", "等待中"),
        progress,
    }
}

/// The options of one line in the list of reference pictures.
fn parse(options: &str) -> (Look, Size) {
    let (mut look, mut font_size) = (look(), 32.0);
    for option in options.split(',').filter(|option| !option.is_empty()) {
        if let Some(size) = option.strip_prefix("fs") {
            font_size = size.parse().unwrap();
        } else if let Some(opacity) = option.strip_prefix("bg") {
            look.background_opacity = opacity.parse().unwrap();
        } else if let Some(order) = option.strip_prefix("order=") {
            look.order = Order::from_code(order).unwrap();
        } else {
            match option {
                "vertical" => look.vertical = true,
                "top" => look.progress_on_top = true,
                "nobar" => look.show_progress = false,
                "nocurrent" => look.show_current = false,
                "thin" => look.bold = false,
                "unlocked" => look.movable = true,
                other => panic!("unknown option {other}"),
            }
        }
    }
    (look, Size::at_most(font_size))
}

fn draw(renderer: &mut Renderer, options: &str) -> Bitmap {
    let (look, size) = parse(options);
    renderer
        .render(&look, &measured("18829:20", 0.5), &size)
        .unwrap()
}

#[test]
fn every_option_has_the_measured_size() {
    let mut renderer = Renderer::new().unwrap();
    for (options, width, height) in [
        ("fs12", 485, 57),
        ("fs14", 485, 57),
        ("fs16", 485, 57),
        ("fs18", 556, 62),
        ("fs20", 672, 67),
        ("fs22", 709, 67),
        ("fs24", 794, 72),
        ("fs28", 845, 72),
        ("fs32", 962, 76),
        ("fs36", 1152, 94),
        ("nocurrent", 457, 76),
        ("nobar", 962, 60),
        ("thin", 930, 76),
        ("top", 962, 76),
        ("vertical", 517, 172),
        ("vertical,top", 517, 172),
        ("vertical,nobar", 517, 156),
        ("order=rnc", 962, 76),
        ("order=crn", 962, 76),
        ("order=cnr", 962, 76),
        ("order=ncr", 962, 76),
        ("order=nrc", 962, 76),
    ] {
        let bitmap = draw(&mut renderer, options);
        assert_eq!((bitmap.width, bitmap.height), (width, height), "{options}");
    }
}

#[test]
fn the_progress_bar_is_where_it_was_measured() {
    let mut renderer = Renderer::new().unwrap();
    let [red, green, blue] = style::TIME;
    let bar = [red, green, blue, 255];
    for (options, y, expected) in [
        ("", 61, bar),
        ("", 64, bar),
        ("", 65, [0; 4]),
        ("top", 11, bar),
        ("top", 15, [0; 4]),
        ("vertical", 157, bar),
        ("nobar", 59, [0; 4]),
    ] {
        assert_eq!(
            draw(&mut renderer, options).rgba(20, y),
            expected,
            "{options} {y}"
        );
    }
}

#[test]
fn backgrounds_and_the_outline_have_the_measured_opacity() {
    let mut renderer = Renderer::new().unwrap();
    for (options, x, y, alpha) in [
        ("", 480, 3, 0),
        ("bg60", 480, 3, 153),
        ("bg100", 480, 3, 255),
        ("bg100", 0, 0, 0),
        ("unlocked", 480, 3, 79),
        ("unlocked", 101, 0, 110),
        ("unlocked", 102, 0, 31),
    ] {
        let bitmap = draw(&mut renderer, options);
        assert_eq!(bitmap.rgba(x, y)[3], alpha, "{options} {x},{y}");
    }
}

#[test]
fn a_vertical_bar_lines_up_on_the_side_it_is_pinned_to() {
    let mut renderer = Renderer::new().unwrap();
    let mut left = |align: f64| {
        let (mut look, size) = parse("vertical");
        look.align = align;
        let bitmap = renderer
            .render(&look, &measured("18829:20", 0.5), &size)
            .unwrap();
        (0..bitmap.width)
            .find(|x| (11..49).any(|y| bitmap.rgba(*x, y)[3] > 100))
            .unwrap()
    };
    assert!(left(1.0) > 260);
    assert!(left(0.0) < 20);
    assert!((121..150).contains(&left(0.5)));
}

/// First and last row with ink of one colour, right of `from`.
fn rows(bitmap: &Bitmap, color: [u8; 3]) -> (i32, i32) {
    let near =
        |pixel: [u8; 4]| pixel[3] > 200 && (0..3).all(|at| pixel[at].abs_diff(color[at]) < 40);
    let mut found =
        (0..bitmap.height - 27).filter(|y| (0..bitmap.width).any(|x| near(bitmap.rgba(x, *y))));
    let first = found.next().unwrap();
    (first, found.last().unwrap())
}

#[test]
fn english_labels_countdown_and_places_share_one_line() {
    let mut renderer = Renderer::new().unwrap();
    for font_size in [32.0, 22.0] {
        let content = Content {
            remaining: entry("Time Left", "13:08"),
            current: entry("Current", "Tristram, Cathedral"),
            next: entry("Next", "Blood Moor, Den of Evil"),
            progress: 0.4,
        };
        let bitmap = renderer
            .render(&look(), &content, &Size::at_most(font_size))
            .unwrap();
        // Capital letters and digits of all three colours start on one row.
        let tops = [style::LABEL, style::TIME, style::CURRENT, style::NEXT]
            .map(|color| rows(&bitmap, color).0);
        assert!(
            tops.iter().max().unwrap() - tops.iter().min().unwrap() <= 1,
            "{tops:?}"
        );
    }
}

#[test]
fn a_blinking_name_keeps_its_place() {
    let mut renderer = Renderer::new().unwrap();
    let (look, size) = parse("");
    let mut content = measured("18829:20", 0.5);
    let lit = renderer.render(&look, &content, &size).unwrap();
    content.current.blank = true;
    let dark = renderer.render(&look, &content, &size).unwrap();
    assert_eq!((dark.width, dark.height), (lit.width, lit.height));
    let ink = |bitmap: &Bitmap, color: [u8; 3]| {
        bitmap
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| **pixel == [color[2], color[1], color[0], 255])
            .count()
    };
    assert!(ink(&lit, style::CURRENT) > 100);
    assert_eq!(ink(&dark, style::CURRENT), 0);
    assert_eq!(ink(&dark, style::NEXT), ink(&lit, style::NEXT));
}

#[test]
fn another_font_uses_its_own_widths_and_the_same_layout() {
    let mut renderer = Renderer::new().unwrap();
    assert!(!renderer.has_font("No Such Font 4711"));
    let family = ["Microsoft JhengHei", "Microsoft YaHei", "Segoe UI"]
        .into_iter()
        .find(|family| renderer.has_font(family))
        .expect("Windows has one of these");
    let (mut look, size) = parse("");
    let usual = renderer
        .render(&look, &measured("18829:20", 0.5), &size)
        .unwrap();
    look.font = Some(family.to_string());
    let other = renderer
        .render(&look, &measured("18829:20", 0.5), &size)
        .unwrap();
    assert_ne!(other.width, usual.width);
    // Nothing is cut off: the margin around the text stays free of ink.
    for x in 0..other.width {
        assert_eq!(other.rgba(x, 0)[3], 0);
        assert_eq!(other.rgba(x, other.height - 1)[3], 0);
    }
    for y in 0..other.height {
        assert_eq!(other.rgba(0, y)[3], 0);
        assert_eq!(other.rgba(other.width - 1, y)[3], 0);
    }
}

#[test]
fn the_bar_follows_the_height_of_the_window_and_not_the_display_scale() {
    let fitted = |height: i32, dpi: u32| Fit::new(32, true, height, dpi);
    let mut renderer = Renderer::new().unwrap();
    for (height, setting, size, right, top) in [
        (2018, 32, (962, 76), 291, 6),
        (1600, 24, (794, 72), 231, 5),
        (1083, 22, (709, 67), 156, 3),
    ] {
        for dpi in [96, 120, 144, 192] {
            let fit = fitted(height, dpi);
            assert_eq!(fit.size.setting, setting);
            assert_eq!((311.5 * fit.scale).round() as i32, right);
            assert_eq!((6.4 * fit.scale).round() as i32, top);
        }
        let bitmap = renderer
            .render(
                &look(),
                &measured("18829:20", 0.5),
                &fitted(height, 96).size,
            )
            .unwrap();
        assert_eq!((bitmap.width, bitmap.height), size);
    }
    for (font_size, height, setting) in [(32, 2160, 32), (16, 1083, 16), (36, 1083, 22)] {
        assert_eq!(Fit::new(font_size, true, height, 192).size.setting, setting);
    }
    // Fixed: the same on every window, by the display scale only.
    for height in [2018, 1083] {
        assert_eq!(Fit::new(32, false, height, 192).size.setting, 32);
        assert_eq!(Fit::new(32, false, height, 96).size.setting, 16);
    }
}

// ── Pictures ──────────────────────────────────────────────────────────

fn save(path: &Path, width: i32, height: i32, pixels: Vec<u8>) {
    image::RgbImage::from_raw(width as u32, height as u32, pixels)
        .unwrap()
        .save(path)
        .unwrap();
}

/// A picture on which finished bars are put side by side.
struct Board {
    width: i32,
    height: i32,
    pixels: Vec<u8>,
}

impl Board {
    fn new(width: i32, height: i32, color: [u8; 3]) -> Self {
        let pixels = color.repeat((width * height) as usize);
        Self {
            width,
            height,
            pixels,
        }
    }

    fn put(&mut self, left: i32, top: i32, x: i32, y: i32, pixel: [u8; 4], premultiplied: bool) {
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

    fn bitmap(&mut self, left: i32, top: i32, bitmap: &Bitmap) {
        for y in 0..bitmap.height {
            for x in 0..bitmap.width {
                self.put(left, top, x, y, bitmap.rgba(x, y), true);
            }
        }
    }
}

fn folder(variable: &str) -> PathBuf {
    PathBuf::from(std::env::var(variable).unwrap_or_else(|_| panic!("{variable} is not set")))
}

/// Compares the bar with the 25 pictures taken from the overlay it replaces.
/// They are somebody else's work, so they stay outside the repository:
///
/// `D2RHUB_TZ_REFERENCE=<folder> D2RHUB_TZ_OUTPUT=<folder> cargo test --lib
/// tz_bar_matches_the_reference_pictures -- --ignored --nocapture`
#[test]
#[ignore = "needs the reference pictures, which are not in the repository"]
fn tz_bar_matches_the_reference_pictures() {
    let reference = folder("D2RHUB_TZ_REFERENCE");
    let list = std::fs::read_to_string(reference.join("清单.txt"))
        .or_else(|_| std::fs::read_to_string(reference.join("清單.txt")))
        .unwrap();
    let mut renderer = Renderer::new().unwrap();
    let mut pairs = Vec::new();
    let mut failed = Vec::new();
    for line in list.lines().filter(|line| line.contains('|')) {
        let line = line.trim_start_matches('\u{feff}');
        let mut parts = line.split('|');
        let (file, time, options) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap_or(""),
        );
        let (minutes, seconds) = time.split_once(':').unwrap();
        let left = minutes.parse::<f64>().unwrap() * 60.0 + seconds.parse::<f64>().unwrap();
        let (look, size) = parse(options.trim());
        let ours = renderer
            .render(&look, &measured(time, 1.0 - left / 1_900_800.0), &size)
            .unwrap();
        let theirs = image::open(reference.join(file)).unwrap().to_rgba8();
        let (width, height) = (theirs.width() as i32, theirs.height() as i32);
        let brightness = |rgb: [u8; 4]| f64::from(rgb[0].max(rgb[1]).max(rgb[2]));
        let (mut difference, mut total) = (0.0, 0.0);
        for y in 0..height.min(ours.height) {
            for x in 0..width.min(ours.width) {
                let pixel = theirs.get_pixel(x as u32, y as u32).0;
                let their = brightness(pixel) * f64::from(pixel[3]) / 255.0;
                difference += (their - brightness(ours.rgba(x, y))).abs();
                total += their;
            }
        }
        let share = difference / total;
        let good = (width, height) == (ours.width, ours.height) && share <= 0.2;
        println!(
            "{file:<14} D2RUO {width}x{height}  ours {}x{}  difference {share:.3}  {}",
            ours.width,
            ours.height,
            if good { "ok" } else { "FAILED" }
        );
        if !good {
            failed.push(file.to_string());
        }
        pairs.push((theirs, ours));
    }
    assert_eq!(pairs.len(), 25);

    let half = pairs
        .iter()
        .map(|(theirs, ours)| ours.width.max(theirs.width() as i32))
        .max()
        .unwrap();
    let height = pairs.iter().map(|(_, ours)| ours.height + 10).sum::<i32>() + 10;
    let mut board = Board::new(half * 2 + 40, height, [58, 58, 92]);
    let mut top = 10;
    for (theirs, ours) in &pairs {
        for (x, y, pixel) in theirs.enumerate_pixels() {
            board.put(10, top, x as i32, y as i32, pixel.0, false);
        }
        for y in 0..ours.height {
            for x in 0..ours.width {
                board.put(half + 30, top, x, y, [0, 0, 0, 255], true);
            }
        }
        board.bitmap(half + 30, top, ours);
        top += ours.height + 10;
    }
    save(
        &folder("D2RHUB_TZ_OUTPUT").join("tz-bar-compare.png"),
        board.width,
        board.height,
        board.pixels,
    );
    assert_eq!(failed, Vec::<String>::new());
}

/// Both sources in the three languages and two sizes, for looking at.
#[test]
#[ignore = "writes a picture to look at"]
fn tz_bar_language_picture() {
    use super::source::{Feed, Origin};
    use super::zones::{Favorites, Zone, ZoneNames, DEFAULT_FAVORITES};
    let favorites = Favorites::new(&DEFAULT_FAVORITES.map(str::to_string));
    let codes = |codes: &[&str], start: i64| Zone {
        names: ZoneNames::Codes(codes.iter().map(|code| code.to_string()).collect()),
        start,
        end: start + 1799,
    };
    let cn = |names: &[&str], start: i64| {
        let names = names.iter().map(|name| name.to_string()).collect();
        Zone::cn(names, start, start + 1799)
    };
    let feed = |origin, zones| Feed {
        zones,
        origin: Some(origin),
        updated_at: Some(0),
        ..Feed::default()
    };
    let feeds = [
        feed(
            Origin::Public,
            vec![
                codes(
                    &["Tristram", "Cathedral", "Catacombs", "Durance_of_Hate"],
                    0,
                ),
                codes(&["Blood_Moor", "Den_of_Evil"], 1800),
            ],
        ),
        feed(
            Origin::Cn,
            vec![
                cn(&["崔斯特姆", "大教堂", "地下墓穴", "憎恨囚牢"], 0),
                cn(&["鲜血荒地", "邪恶洞穴"], 1800),
            ],
        ),
        Feed::default(),
        feed(Origin::Public, Vec::new()),
    ];
    let mut renderer = Renderer::new().unwrap();
    let mut bars = Vec::new();
    for feed in &feeds {
        for font_size in [32.0, 22.0] {
            for language in [Traditional, Simplified, English] {
                let content = super::window::content(feed, 720, &favorites, language);
                check_script(&content, language);
                bars.push(
                    renderer
                        .render(&look(), &content, &Size::at_most(font_size))
                        .unwrap(),
                );
            }
        }
    }
    let width = bars.iter().map(|bar| bar.width).max().unwrap() + 20;
    let height = bars.iter().map(|bar| bar.height + 8).sum::<i32>() + 8;
    let mut board = Board::new(width, height, [38, 38, 42]);
    let mut top = 8;
    for bar in &bars {
        board.bitmap(10, top, bar);
        top += bar.height + 8;
    }
    save(
        &folder("D2RHUB_TZ_OUTPUT").join("tz-bar-languages.png"),
        board.width,
        board.height,
        board.pixels,
    );
}

fn check_script(content: &Content, language: Language) {
    for entry in [&content.remaining, &content.current, &content.next] {
        for text in [&entry.label, &entry.value] {
            let chinese = super::text::is_chinese(text);
            assert!(!(chinese && language == English), "{text}");
        }
    }
}

#[test]
fn english_bars_contain_no_chinese_whatever_the_source_says() {
    use super::source::Feed;
    use super::zones::{Favorites, TokenProblem};
    for language in [Traditional, Simplified, English] {
        let content = super::window::content(&Feed::default(), 0, &Favorites::default(), language);
        check_script(&content, language);
        for problem in [
            TokenProblem::Required,
            TokenProblem::Expired,
            TokenProblem::Invalid,
        ] {
            let text = problem.text(language);
            assert_eq!(
                language == English,
                !super::text::is_chinese(text),
                "{text}"
            );
        }
    }
}

use super::catalog;
use super::look;
use super::render::{boxes, clock, key_boxes, Cell, Fonts, Layout, Painter};
use super::settings::{Corner, Effect, Look};
use crate::capabilities::game_overlay::paint::Bitmap;
use crate::capabilities::game_overlay::pictures::{folder, Board};
use std::time::Instant;

fn corner(name: &str) -> Corner {
    match name {
        "tl" => Corner::Tl,
        "tr" => Corner::Tr,
        "bl" => Corner::Bl,
        _ => Corner::Br,
    }
}

/// One picture, described as in the list of reference pictures: options, then
/// `skill:left/total:first key:second key` for every icon.
struct Sample {
    layout: Layout,
    cells: Vec<Cell>,
    movable: bool,
    center: bool,
}

impl Sample {
    fn parse(text: &str, scale: f64) -> Self {
        let mut parts = text.split(';');
        let mut sample = Self {
            layout: Layout {
                look: Look::default(),
                per_row: 10,
                name: String::new(),
                scale,
            },
            cells: Vec::new(),
            movable: false,
            center: false,
        };
        for option in parts.next().unwrap().split(' ') {
            sample.option(option);
        }
        sample.cells = parts.map(parse_cell).collect();
        sample
    }

    fn option(&mut self, option: &str) {
        let look = &mut self.layout.look;
        match option {
            "" => {}
            "key" => look.show_key = true,
            "mmss" => look.minutes = true,
            "bar" => look.effect = Effect::Bar,
            "none" => look.effect = Effect::None,
            "notimer" => look.show_timer = false,
            "unlocked" => self.movable = true,
            "center" => self.center = true,
            _ => {
                let number = |prefix: &str| option.strip_prefix(prefix)?.parse::<u32>().ok();
                if let Some(name) = option.strip_prefix("name=") {
                    look.show_name = true;
                    self.layout.name = name.replace('_', " ");
                } else if let Some(name) = option.strip_prefix("tp=") {
                    look.timer_pos = corner(name);
                } else if let Some(name) = option.strip_prefix("kp=") {
                    look.key_pos = corner(name);
                } else if let Some(size) = number("tf") {
                    look.timer_font = size;
                } else if let Some(size) = number("kf") {
                    look.key_font = size;
                } else if let Some(count) = number("per") {
                    self.layout.per_row = count;
                } else if let Some(percent) = number("bg") {
                    look.background = percent;
                } else {
                    look.icon = number("i").unwrap_or_else(|| panic!("option {option}"));
                }
            }
        }
    }

    fn flash(&self) -> bool {
        self.cells.iter().any(|cell| cell.warning)
    }

    /// `None` when nothing changed since the last picture.
    fn draw(&self, painter: &mut Painter) -> Option<Bitmap> {
        let flash = self.flash();
        if self.center {
            painter.center(&self.layout, &self.cells[0], flash)
        } else {
            painter.panel(&self.layout, &self.cells, flash, self.movable)
        }
        .unwrap()
    }

    fn picture(&self, painter: &mut Painter) -> Bitmap {
        painter.forget();
        self.draw(painter).unwrap()
    }
}

fn parse_cell(text: &str) -> Cell {
    let mut parts = text.split(':');
    let mut next = || parts.next().unwrap_or("");
    let skill = next().parse().unwrap();
    let time = next();
    let times = time.trim_end_matches('!').split_once('/');
    let milliseconds = |seconds: &str| seconds.parse::<i64>().unwrap() * 1_000;
    Cell {
        skill,
        first_key: next().to_string(),
        second_key: next().to_string(),
        left: times.map(|(left, _)| milliseconds(left)),
        total: times.map_or(1, |(_, total)| milliseconds(total)),
        warning: time.ends_with('!'),
    }
}

#[test]
fn time_is_never_rounded_up() {
    for (left, seconds, minutes) in [
        (99_999, "99", "1:39"),
        (1_000, "1", "0:01"),
        (999, "0", "0:00"),
        (993_000, "993", "16:33"),
        (5_900, "5", "0:05"),
    ] {
        assert_eq!(clock(left, false), seconds);
        assert_eq!(clock(left, true), minutes);
    }
}

#[test]
fn every_option_has_the_measured_size() {
    let mut painter = Painter::new().unwrap();
    for (options, width, height) in [
        ("i80", 512, 102),
        ("i80 per4 name=T", 348, 209),
        ("i40 per4 name=T", 188, 129),
        ("i50 per4 name=T", 228, 149),
        ("i70 per4 name=T", 308, 189),
        ("i140 per4 name=T", 588, 329),
        ("i140 per4", 588, 304),
        ("i50 per4", 228, 124),
        ("i80 per4", 348, 184),
    ] {
        let sample = Sample::parse(&format!("{options};155;149;50;40;58;57"), 1.0);
        let bitmap = sample.picture(&mut painter);
        assert_eq!((bitmap.width, bitmap.height), (width, height), "{options}");
    }
    let two = Sample::parse("i80;155;149", 1.0).picture(&mut painter);
    assert_eq!((two.width, two.height), (184, 102));
}

/// Every size of icon and text, every corner and both ways to write the time,
/// on windows smaller than the main one: the countdown stays on its icon, and
/// texts do not meet more than they do on the main window.
#[test]
fn small_windows_are_as_readable_as_the_main_one() {
    const SIZES: [u32; 6] = [8, 14, 18, 24, 30, 36];
    let (mut tried, mut cut, mut worse) = (0, 0, 0);
    std::thread::scope(|scope| {
        let work: Vec<_> = [720, 900, 1_083, 1_440, 1_800]
            .map(|height| scope.spawn(move || check_window(height, &SIZES)))
            .into_iter()
            .collect();
        for thread in work {
            let (a, b, c) = thread.join().unwrap();
            (tried, cut, worse) = (tried + a, cut + b, worse + c);
        }
    });
    assert_eq!((tried, cut, worse), (31_680, 0, 0));
}

fn check_window(height: i32, sizes: &[u32]) -> (u32, u32, u32) {
    let mut painter = Painter::new().unwrap();
    let small = look::scale(height, true, 96);
    let (mut tried, mut cut, mut worse) = (0, 0, 0);
    for icon in (40..=140).step_by(10) {
        for (timer_font, key_font) in sizes
            .iter()
            .flat_map(|timer| sizes.iter().map(move |key| (*timer, *key)))
        {
            for (key_pos, timer_pos) in [
                (Corner::Tl, Corner::Br),
                (Corner::Tl, Corner::Bl),
                (Corner::Tr, Corner::Br),
                (Corner::Tr, Corner::Bl),
            ] {
                for (total, minutes) in [(15, false), (348, false), (599, true), (600, true)] {
                    let look = Look {
                        icon,
                        timer_font,
                        key_font,
                        key_pos,
                        timer_pos,
                        minutes,
                        show_key: true,
                        ..Look::default()
                    };
                    let (is_cut, overlap) = overlap(&mut painter, &look, total, small);
                    let (_, usual) = overlap_on_main(&mut painter, &look, total);
                    tried += 1;
                    cut += u32::from(is_cut);
                    worse += u32::from(overlap - usual > 0.01);
                }
            }
        }
    }
    (tried, cut, worse)
}

fn overlap_on_main(painter: &mut Painter, look: &Look, total: i64) -> (bool, f64) {
    overlap(painter, look, total, 1.0)
}

/// Whether the countdown leaves its icon, and the share of the icon on which
/// it meets a key.
fn overlap(painter: &mut Painter, look: &Look, total: i64, scale: f64) -> (bool, f64) {
    let letters = painter.letters();
    let cell = Cell {
        skill: 155,
        first_key: "F4".to_string(),
        second_key: "MID".to_string(),
        left: Some(total * 1_000),
        total: total * 1_000,
        warning: false,
    };
    let icon = look::icon_pixels(look.icon, scale);
    let cells = std::slice::from_ref(&cell);
    let fonts = Fonts::new(letters, cells, look, icon, scale, true).unwrap();
    let time = clock(cell.total, look.minutes);
    let timer = boxes(
        letters,
        icon,
        look.timer_pos,
        [(&time, fonts.timer), ("", 0)],
    )
    .unwrap();
    let timer = &timer[0];
    let is_cut =
        timer.left < 0 || timer.left + timer.width > icon || timer.ink.0 < 0 || timer.ink.1 > icon;
    let keys = key_boxes(letters, icon, &cell, look, scale, &fonts).unwrap();
    let shared: i32 = keys
        .iter()
        .map(|key| {
            let length = |from: i32, to: i32| (to.min(icon) - from.max(0)).max(0);
            let across = length(
                key.left.max(timer.left),
                (key.left + key.width).min(timer.left + timer.width),
            );
            across * length(key.ink.0.max(timer.ink.0), key.ink.1.min(timer.ink.1))
        })
        .sum();
    (is_cut, f64::from(shared) / f64::from(icon * icon))
}

#[test]
fn only_what_changed_is_painted_again_and_looks_as_if_all_was() {
    let mut painter = Painter::new().unwrap();
    let mut fresh = Painter::new().unwrap();
    for options in ["i80 key", "i80 bar bg40 name=T", "i80 none unlocked"] {
        for scale in [1.0, 1_083.0 / 2_018.0] {
            let cells = ";155:20/20:F9;149:9/60!:F10;58:300/301:F1:MID;57::F2";
            let mut sample = Sample::parse(&format!("{options}{cells}"), scale);
            assert!(sample.draw(&mut painter).is_some());
            assert!(sample.draw(&mut painter).is_none(), "nothing changed");
            let mut last = None;
            for _ in 0..40 {
                for cell in &mut sample.cells {
                    cell.left = cell.left.map(|left| left - 170);
                }
                last = sample.draw(&mut painter).or(last);
            }
            let whole = sample.picture(&mut fresh);
            assert!(last.unwrap().pixels == whole.pixels, "{options} {scale}");
        }
    }
}

#[test]
fn an_unknown_skill_is_a_plain_square() {
    let mut painter = Painter::new().unwrap();
    let bitmap = Sample::parse("i80;9999:5/9", 1.0).picture(&mut painter);
    assert_eq!((bitmap.width, bitmap.height), (102, 102));
    assert_eq!(bitmap.rgba(20, 20)[3], 255);
}

/// What counts is the time of a release build; this only finds something that
/// has become slow by magnitudes.
#[test]
fn six_running_timers_are_painted_quickly() {
    let mut painter = Painter::new().unwrap();
    let mut sample = Sample::parse(
        "i80 key;155:200/220:F1;149:200/220:F2;40:200/276:F3;58:300/301:F4;57:60/60;50:9/9",
        1.0,
    );
    sample.draw(&mut painter);
    let started = Instant::now();
    for _ in 0..30 {
        for cell in &mut sample.cells {
            cell.left = cell.left.map(|left| left - 33);
        }
        sample.draw(&mut painter);
    }
    let spent = started.elapsed();
    println!("one second of six timers: {spent:?}");
    assert!(spent.as_secs() < 15, "{spent:?}");
}

type Rgba = image::RgbaImage;

/// Colours on black, as the reference program compares them.
fn on_black(picture: &Rgba) -> Vec<f64> {
    picture
        .pixels()
        .flat_map(|pixel| {
            let [red, green, blue, alpha] = pixel.0.map(f64::from);
            [red, green, blue].map(|value| value * alpha / 255.0)
        })
        .collect()
}

fn ours_on_black(bitmap: &Bitmap) -> Vec<f64> {
    let pixels = bitmap.pixels.as_chunks::<4>().0;
    pixels
        .iter()
        .flat_map(|pixel| [pixel[2], pixel[1], pixel[0]].map(f64::from))
        .collect()
}

fn average(ours: &[f64], theirs: &[f64]) -> f64 {
    let sum: f64 = ours.iter().zip(theirs).map(|(a, b)| (a - b).abs()).sum();
    sum / ours.len() as f64
}

struct Compared {
    file: String,
    theirs: Rgba,
    ours: Bitmap,
    average: f64,
    /// Share of the pixels that differ by more than 40.
    far: f64,
}

/// The pictures only tell whole seconds, so every icon looks for the best
/// match within its own.
fn compare(file: &str, spec: &str, theirs: Rgba) -> Option<Compared> {
    let mut painter = Painter::new().unwrap();
    let mut sample = Sample::parse(spec, 1.0);
    let mut ours = sample.picture(&mut painter);
    if (ours.width as u32, ours.height as u32) != theirs.dimensions() {
        println!(
            "{file}: {:?} but ours {}x{}",
            theirs.dimensions(),
            ours.width,
            ours.height
        );
        return None;
    }
    let wanted = on_black(&theirs);
    let mut best = average(&ours_on_black(&ours), &wanted);
    for index in 0..sample.cells.len() {
        let Some(start) = sample.cells[index].left else {
            continue;
        };
        let mut keep = start;
        for part in 1..20 {
            sample.cells[index].left = Some(start + part * 50);
            let Some(tried) = sample.draw(&mut painter) else {
                continue;
            };
            let difference = average(&ours_on_black(&tried), &wanted);
            if difference < best {
                (best, keep, ours) = (difference, start + part * 50, tried);
            }
        }
        sample.cells[index].left = Some(keep);
        sample.draw(&mut painter);
    }
    let far = ours_on_black(&ours)
        .as_chunks::<3>()
        .0
        .iter()
        .zip(wanted.as_chunks::<3>().0)
        .filter(|(ours, theirs)| ours.iter().zip(*theirs).any(|(a, b)| (a - b).abs() > 40.0))
        .count();
    let far = far as f64 / f64::from(ours.width * ours.height);
    Some(Compared {
        file: file.to_string(),
        theirs,
        ours,
        average: best,
        far,
    })
}

/// Compares with the 26 pictures of the overlay the user had before. They are
/// somebody else's work, so they stay outside the repository:
///
/// `D2RHUB_SKILL_TIMER_REFERENCE=<folder> D2RHUB_SKILL_TIMER_OUTPUT=<folder>
/// cargo test --lib skill_timer_matches_the_reference_pictures -- --ignored
/// --nocapture`
#[test]
#[ignore = "needs the reference pictures, which are not in the repository"]
fn skill_timer_matches_the_reference_pictures() {
    let reference = folder("D2RHUB_SKILL_TIMER_REFERENCE");
    let list = std::fs::read_to_string(reference.join("清單.txt")).unwrap();
    let lines: Vec<(String, String)> = list
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|line| line.split_once('|'))
        .map(|(file, spec)| (file.to_string(), spec.trim().to_string()))
        .collect();
    assert_eq!(lines.len(), 26);
    let work = std::sync::Mutex::new(lines.iter().enumerate());
    let results = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let Some((index, (file, spec))) = work.lock().unwrap().next() else {
                    break;
                };
                let theirs = image::open(reference.join(file)).unwrap().to_rgba8();
                let compared = compare(file, spec, theirs);
                results.lock().unwrap().push((index, compared));
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by_key(|(index, _)| *index);
    let compared: Vec<Compared> = results.into_iter().filter_map(|(_, it)| it).collect();
    let mut bad = 26 - compared.len();
    for it in &compared {
        let good = it.average <= 2.5 && it.far < 0.004;
        bad += usize::from(!good);
        println!(
            "{} {}x{} average {:.2}, far {:.2}% {}",
            it.file,
            it.ours.width,
            it.ours.height,
            it.average,
            it.far * 100.0,
            if good { "ok" } else { "FAILED" }
        );
    }

    // Left theirs, middle ours, right the difference three times as strong.
    let widest = compared.iter().map(|it| it.ours.width).max().unwrap();
    let height: i32 = compared.iter().map(|it| it.ours.height + 10).sum();
    let mut board = Board::new(widest * 3 + 40, height + 10, [60, 60, 100]);
    let mut top = 10;
    for it in &compared {
        let (middle, right) = (widest + 20, widest * 2 + 30);
        for (x, y, pixel) in it.theirs.enumerate_pixels() {
            let (x, y) = (x as i32, y as i32);
            let ours = it.ours.rgba(x, y);
            let mut strongest = 0;
            for (value, ours) in pixel.0.iter().zip(ours).take(3) {
                let theirs = u32::from(*value) * u32::from(pixel.0[3]) / 255;
                strongest = strongest.max(theirs.abs_diff(u32::from(ours)));
            }
            let light = (strongest * 3).min(255) as u8;
            for left in [10, middle] {
                board.put(left, top, x, y, [0, 0, 0, 255], true);
            }
            board.put(10, top, x, y, pixel.0, false);
            board.put(right, top, x, y, [light, light, light, 255], true);
        }
        board.bitmap(middle, top, &it.ours);
        top += it.ours.height + 10;
    }
    board.save(&folder("D2RHUB_SKILL_TIMER_OUTPUT").join("skill-timer-compare.png"));
    assert_eq!(bad, 0);
}

/// The panel as it looks with every option, on a dark green game.
#[test]
#[ignore = "writes a picture to look at"]
fn skill_timer_picture() {
    const SMALL: f64 = 1_083.0 / 2_018.0;
    let class =
        |id| catalog::class_name(id, crate::capabilities::game_overlay::Language::Traditional);
    let sorceress = format!("name=練功_({})", class("sor"));
    let skills = "155:148/220;149:148/220;40:276/276;58:301/552;57";
    let keys = "155:148/220:F1;149:148/220:F2;40:276/276:F3;58:301/552:F4:MID;57::F5";
    let samples: Vec<Bitmap> = [
        (format!("i80;{skills}"), 1.0),
        (
            "i80;267:201/348;278:96/348;254:9/15;280:12/15;270:12/15;255".to_string(),
            1.0,
        ),
        (
            "i80;155:8/220!;149:8/220!;40:120/276;58:301/552;57".to_string(),
            1.0,
        ),
        (format!("i80 bar;{skills}"), 1.0),
        (format!("i80 none;{skills}"), 1.0),
        (format!("i80 mmss;{skills}"), 1.0),
        (format!("i80 key {sorceress};{keys}"), 1.0),
        (format!("i80 bg60 per3 {sorceress};{skills}"), 1.0),
        (format!("i80 unlocked;{skills}"), 1.0),
        (format!("i80;{skills}"), SMALL),
        (format!("i80 key;{keys}"), SMALL),
        ("center i140;270:4/15!".to_string(), 1.0),
    ]
    .iter()
    .map(|(spec, scale)| Sample::parse(spec, *scale).picture(&mut Painter::new().unwrap()))
    .collect();
    let height: i32 = samples.iter().map(|it| it.height + 14).sum();
    let widest = samples.iter().map(|it| it.width).max().unwrap();
    let mut board = Board::new(widest + 28, height + 14, [52, 56, 40]);
    let mut top = 14;
    for sample in &samples {
        board.bitmap(14, top, sample);
        top += sample.height + 14;
    }
    board.save(&folder("D2RHUB_SKILL_TIMER_OUTPUT").join("skill-timer-looks.png"));
}

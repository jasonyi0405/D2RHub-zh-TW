use super::model::Frame;
use super::paint::Artwork;
use super::Language;
use crate::capabilities::game_overlay::paint::{tip, Bitmap};

const FRAMES: [Frame; 3] = [Frame::Normal, Frame::Pressed, Frame::Hover];
const MOVE_FRAME: [u8; 4] = [80, 200, 255, 255];

fn pixels(bitmap: &Bitmap) -> Vec<[u8; 4]> {
    (0..bitmap.height)
        .flat_map(|y| (0..bitmap.width).map(move |x| (x, y)))
        .map(|(x, y)| bitmap.rgba(x, y))
        .collect()
}

#[test]
fn every_picture_is_distinct_and_leaves_no_hole_for_clicks() {
    let mut artwork = Artwork::load().unwrap();
    for size in [42, 60, 112, 140] {
        let faces: Vec<_> = [false, true]
            .into_iter()
            .flat_map(|confirm| FRAMES.map(|frame| (confirm, frame)))
            .map(|(confirm, frame)| {
                let bitmap = artwork.button(confirm, frame, false, size);
                assert_eq!((bitmap.width, bitmap.height), (size, size));
                pixels(&bitmap)
            })
            .collect();
        for (index, face) in faces.iter().enumerate() {
            assert!(face
                .iter()
                .all(|[red, green, blue, alpha]| *alpha > 0 && red.max(green).max(blue) <= alpha));
            assert!(face.iter().any(|pixel| pixel[3] == 255));
            assert!(!faces[..index].contains(face));
        }
    }
}

#[test]
fn move_mode_outlines_all_four_sides_without_touching_the_plain_picture() {
    let mut artwork = Artwork::load().unwrap();
    let moving = artwork.button(false, Frame::Normal, true, 112);
    let outlined = |x: i32, y: i32| moving.rgba(x, y) == MOVE_FRAME;
    assert!((0..112).any(|x| outlined(x, 0)) && (0..112).any(|x| !outlined(x, 0)));
    assert!((0..112).any(|x| outlined(x, 111)));
    assert!((0..112).any(|y| outlined(0, y)));
    assert!((0..112).any(|y| outlined(111, y)));

    let plain = artwork.button(false, Frame::Normal, false, 112);
    assert!(!pixels(&plain).contains(&MOVE_FRAME));
}

#[test]
fn tips_grow_with_the_window_and_draw_readable_text() {
    for (text, language) in [
        ("再按一次就開新房", Language::Traditional),
        ("再按一次就开新房", Language::Simplified),
        ("Click again to start a new room", Language::English),
    ] {
        let small = tip(text, language, 0.5).unwrap();
        let large = tip(text, language, 1.0).unwrap();
        let two_lines = tip(&format!("{text}\n{text}"), language, 1.0).unwrap();
        assert!(large.width > small.width && large.height > small.height);
        assert!(two_lines.height > large.height);
        assert!(pixels(&large)
            .iter()
            .any(|[red, green, _, alpha]| *red > 200 && *green > 180 && *alpha == 255));
    }
}

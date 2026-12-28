use super::geometry::Rect;
use super::mover::*;
use super::Language;

const PANEL: Rect = Rect {
    left: 100,
    top: 50,
    width: 200,
    height: 40,
};
const OVER: (i32, i32) = (150, 60);
const CTRL_ALT: Keys = Keys {
    ctrl: true,
    alt: true,
    shift: false,
};
const NONE: Keys = Keys {
    ctrl: false,
    alt: false,
    shift: false,
};

fn started() -> Mover {
    let mut mover = Mover::default();
    mover.look(CTRL_ALT, OVER, Some(PANEL));
    assert!(mover.right_down(0));
    assert!(!mover.right_up());
    mover.look(NONE, OVER, Some(PANEL));
    assert!(mover.is_moving() && mover.is_clickable());
    mover
}

#[test]
fn only_ctrl_and_alt_together_over_the_panel_make_it_clickable() {
    let mut mover = Mover::default();
    for ctrl in [false, true] {
        for alt in [false, true] {
            for shift in [false, true] {
                let keys = Keys { ctrl, alt, shift };
                mover.look(keys, OVER, Some(PANEL));
                assert_eq!(mover.is_clickable(), ctrl && alt && !shift, "{keys:?}");
                mover.look(keys, (99, 60), Some(PANEL));
                assert!(!mover.is_clickable());
                mover.look(keys, OVER, None);
                assert!(!mover.is_clickable());
            }
        }
    }
    mover.look(CTRL_ALT, OVER, Some(PANEL));
    assert_eq!(mover.tip(), Some(Tip::RightClickToMove));
    mover.look(NONE, OVER, Some(PANEL));
    assert_eq!(mover.tip(), None);
}

#[test]
fn a_right_click_without_the_keys_never_starts_moving() {
    let mut mover = Mover::default();
    assert!(!mover.right_down(0));
    assert!(!mover.right_up());
    assert!(!mover.is_moving() && !mover.left_down(0, OVER, &PANEL, 1.0));
}

#[test]
fn the_click_that_starts_moving_does_not_pin_but_the_next_one_does() {
    let mut mover = started();
    assert_eq!(mover.tip(), Some(Tip::DragThenRightClick));
    assert!(!mover.right_up(), "a release that began elsewhere");
    assert!(!mover.right_down(10));
    assert!(mover.right_up());
    assert!(!mover.is_moving() && !mover.is_clickable());
}

#[test]
fn moving_in_the_game_pins_after_fifteen_idle_seconds() {
    let mut mover = started();
    assert!(!mover.timed_out(15_000));
    assert!(mover.timed_out(15_001));
    assert!(mover.left_down(10_000, OVER, &PANEL, 0.0));
    assert!(!mover.timed_out(90_000), "still held");
    assert!(mover.drag(90_000, (400, 300)));
    assert!(mover.drag_ended(91_000));
    assert!(!mover.timed_out(106_000));
    assert!(mover.timed_out(106_001));
}

#[test]
fn unlocking_in_the_settings_lasts_until_it_is_locked() {
    let mut mover = Mover::default();
    assert!(!mover.set_unlocked(true));
    assert_eq!(mover.tip(), Some(Tip::DragThenLock));
    assert!(!mover.timed_out(u64::MAX));
    assert!(!mover.hidden() && mover.is_unlocked());
    assert!(mover.is_clickable());
    assert!(mover.set_unlocked(false), "locking pins");
    assert!(!mover.is_clickable());

    mover.set_unlocked(true);
    assert!(!mover.right_down(0));
    assert!(mover.right_up(), "a right click locks too");
    assert!(!mover.is_unlocked());
}

#[test]
fn hiding_pins_what_was_being_moved_in_the_game() {
    let mut mover = started();
    assert!(mover.hidden());
    assert!(!mover.is_clickable());
}

#[test]
fn the_pinned_edge_stays_under_the_cursor_when_the_text_grows() {
    let mut mover = started();
    assert!(mover.left_down(0, (290, 60), &PANEL, 1.0));
    assert!(mover.drag(0, (390, 160)));
    assert_eq!(mover.dragged_to(200), Some((200, 150)));
    assert_eq!(mover.dragged_to(230), Some((170, 150)), "same right edge");

    let mut mover = started();
    assert!(mover.left_down(0, OVER, &PANEL, 0.0));
    assert_eq!(mover.dragged_to(200), Some((100, 50)));
    assert_eq!(mover.dragged_to(230), Some((100, 50)), "same left edge");
}

#[test]
fn tips_exist_in_three_languages() {
    for tip in [
        Tip::RightClickToMove,
        Tip::DragThenRightClick,
        Tip::DragThenLock,
    ] {
        let texts = [
            Language::Traditional,
            Language::Simplified,
            Language::English,
        ]
        .map(|language| tip.text(language));
        assert!(texts[0] != texts[1] && texts[1] != texts[2]);
        assert!(texts[2].is_ascii());
    }
}

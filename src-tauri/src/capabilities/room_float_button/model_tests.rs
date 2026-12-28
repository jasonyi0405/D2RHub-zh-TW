use super::model::*;
use super::settings::{FloatButtonPosition, FloatButtonSize};

const CLIENT: Rect = Rect {
    left: 0,
    top: 0,
    width: 3840,
    height: 2018,
};

fn position(anchor: f64, offset_x: f64, offset_y: f64) -> FloatButtonPosition {
    FloatButtonPosition {
        anchor,
        offset_x,
        offset_y,
    }
}

fn hovering() -> Interaction {
    let mut interaction = Interaction::default();
    interaction.pointer_entered();
    interaction
}

fn left_click(interaction: &mut Interaction, now: u64, running: bool) -> Option<Click> {
    interaction.left_down(now, (0, 0), &Rect::default());
    interaction.left_up(now, running)
}

fn right_click(interaction: &mut Interaction, now: u64) -> Option<RightClick> {
    interaction.right_down();
    interaction.right_up(now)
}

#[test]
fn default_place_uses_client_height_units_on_any_monitor() {
    let units = FloatButtonSize::default().units();
    let unit = 2018.0 / 2160.0;
    let place_ = place(&CLIENT, &FloatButtonPosition::default(), units);
    assert_eq!(place_.left, (40.0_f64 * unit).round() as i32);
    assert_eq!(place_.top, place_.left);
    assert_eq!(place_.width, (120.0_f64 * unit).round() as i32);

    let second_monitor = Rect {
        left: -3840,
        top: -500,
        ..CLIENT
    };
    let moved = place(&second_monitor, &FloatButtonPosition::default(), units);
    assert_eq!(moved.left, place_.left - 3840);
    assert_eq!(moved.top, place_.top - 500);
}

#[test]
fn anchored_places_follow_the_window_and_never_leave_it() {
    let wide = Rect {
        width: 5000,
        ..CLIENT
    };
    let right = position(1.0, -200.0, 40.0);
    let gap = |client: &Rect| client.right() - place(client, &right, 120.0).right();
    assert_eq!(gap(&CLIENT), gap(&wide));

    let middle = position(0.5, 0.0, 40.0);
    assert_eq!(place(&wide, &middle, 120.0).left, 2500);

    let outside = place(&CLIENT, &position(1.0, 900.0, 2159.0), 120.0);
    assert_eq!(outside.right(), CLIENT.right());
    assert_eq!(outside.bottom(), CLIENT.bottom());
    let outside = place(&CLIENT, &position(0.0, -900.0, 0.0), 120.0);
    assert_eq!((outside.left, outside.top), (0, 0));
}

#[test]
fn dragging_keeps_the_grabbed_point_and_picks_the_nearest_third() {
    let mut interaction = hovering();
    assert_eq!(
        right_click(&mut interaction, 0),
        Some(RightClick::StartedMoving)
    );
    for (target, anchor) in [((300, 300), 0.0), ((1900, 300), 0.5), ((3600, 300), 1.0)] {
        let button = place(&CLIENT, &interaction.position, 120.0);
        let grab = (button.left + 10, button.top + 20);
        assert!(interaction.left_down(0, grab, &button));
        assert!(interaction.dragged(0, target, &CLIENT, button.width));
        assert_eq!(interaction.left_up(0, false), None);
        let moved = place(&CLIENT, &interaction.position, 120.0);
        assert_eq!((moved.left, moved.top), (target.0 - 10, target.1 - 20));
        assert_eq!(interaction.position.anchor, anchor);
    }

    let button = place(&CLIENT, &interaction.position, 120.0);
    interaction.left_down(0, (button.left, button.top), &button);
    interaction.dragged(0, (9_000, 9_000), &CLIENT, button.width);
    let edge = place(&CLIENT, &interaction.position, 120.0);
    assert_eq!(
        (edge.right(), edge.bottom()),
        (CLIENT.right(), CLIENT.bottom())
    );
}

#[test]
fn tip_moves_above_or_left_when_the_window_has_no_room() {
    let button = Rect {
        left: 100,
        top: 100,
        width: 120,
        height: 120,
    };
    assert_eq!(tip_origin(&CLIENT, &button, 300, 90), (100, 230));
    let corner = Rect {
        left: CLIENT.right() - 120,
        top: CLIENT.bottom() - 120,
        ..button
    };
    assert_eq!(
        tip_origin(&CLIENT, &corner, 300, 90),
        (CLIENT.right() - 300, corner.top - 10 - 90)
    );
}

#[test]
fn only_a_second_press_within_the_window_fires() {
    let mut interaction = hovering();
    assert_eq!(left_click(&mut interaction, 0, false), Some(Click::Armed));
    assert_eq!(
        left_click(&mut interaction, ARM_MS, false),
        Some(Click::Armed)
    );
    let fired = ARM_MS * 2 - 1;
    assert_eq!(
        left_click(&mut interaction, fired, false),
        Some(Click::Fire)
    );
    assert_eq!(
        left_click(&mut interaction, fired + COOLDOWN_MS - 1, false),
        Some(Click::CoolingDown)
    );
    assert_eq!(
        left_click(&mut interaction, fired + COOLDOWN_MS, false),
        Some(Click::Armed)
    );
}

#[test]
fn a_running_workflow_refuses_and_disarms() {
    let mut interaction = hovering();
    assert_eq!(left_click(&mut interaction, 0, false), Some(Click::Armed));
    assert_eq!(
        left_click(&mut interaction, 100, true),
        Some(Click::WorkflowRunning)
    );
    assert_eq!(left_click(&mut interaction, 200, false), Some(Click::Armed));
}

#[test]
fn releasing_outside_or_hiding_cancels_a_press() {
    let mut interaction = hovering();
    interaction.left_down(0, (0, 0), &Rect::default());
    interaction.pointer_left();
    interaction.pointer_entered();
    assert_eq!(interaction.left_up(0, false), None);

    assert_eq!(left_click(&mut interaction, 0, false), Some(Click::Armed));
    interaction.hidden();
    interaction.pointer_entered();
    assert_eq!(left_click(&mut interaction, 10, false), Some(Click::Armed));
}

#[test]
fn move_mode_never_fires_and_a_right_click_must_begin_on_the_button() {
    let mut interaction = hovering();
    assert_eq!(interaction.right_up(0), None);
    left_click(&mut interaction, 0, false);
    right_click(&mut interaction, 10);
    assert_eq!(left_click(&mut interaction, 20, false), None);
    assert_eq!(left_click(&mut interaction, 30, false), None);
    assert_eq!(right_click(&mut interaction, 40), Some(RightClick::Pinned));
    assert_eq!(left_click(&mut interaction, 50, false), Some(Click::Armed));
}

#[test]
fn move_mode_times_out_only_while_nothing_is_dragged() {
    let mut interaction = hovering();
    right_click(&mut interaction, 0);
    assert!(!interaction.move_timed_out(MOVE_IDLE_MS));
    assert!(interaction.move_timed_out(MOVE_IDLE_MS + 1));
    interaction.left_down(MOVE_IDLE_MS, (0, 0), &Rect::default());
    assert!(!interaction.move_timed_out(MOVE_IDLE_MS * 9));
    interaction.drag_ended(MOVE_IDLE_MS * 9);
    assert!(!interaction.move_timed_out(MOVE_IDLE_MS * 10));
    assert!(interaction.pin());
    assert!(!interaction.pin());
}

#[test]
fn face_shows_each_state() {
    let mut interaction = Interaction::default();
    let idle = interaction.face(0, false, true);
    assert_eq!(
        (idle.confirm, idle.frame, idle.tip),
        (false, Frame::Normal, None)
    );

    interaction.pointer_entered();
    for auto_followers in [true, false] {
        assert_eq!(
            interaction.face(0, false, auto_followers).tip,
            Some(Tip::Idle { auto_followers })
        );
    }
    interaction.left_down(0, (0, 0), &Rect::default());
    assert_eq!(interaction.face(0, false, true).frame, Frame::Pressed);
    interaction.left_up(0, false);
    let armed = interaction.face(1, false, true);
    assert_eq!((armed.confirm, armed.tip), (true, Some(Tip::PressAgain)));
    let running = interaction.face(ARM_MS, true, true);
    assert_eq!((running.confirm, running.tip), (true, Some(Tip::Running)));

    right_click(&mut interaction, 0);
    interaction.pointer_left();
    let moving = interaction.face(0, true, true);
    assert_eq!(
        (moving.moving, moving.confirm, moving.tip),
        (true, false, Some(Tip::Moving))
    );
}

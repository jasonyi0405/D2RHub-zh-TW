//! Placement and interaction rules of the room button, free of Win32 calls.
//! Times are milliseconds from one monotonic clock.

use super::settings::{FloatButtonPosition, UNITS_PER_HEIGHT};

pub(super) const ARM_MS: u64 = 1_500;
pub(super) const COOLDOWN_MS: u64 = 3_000;
pub(super) const MOVE_IDLE_MS: u64 = 15_000;

/// Physical screen pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Rect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub(super) fn right(&self) -> i32 {
        self.left + self.width
    }

    pub(super) fn bottom(&self) -> i32 {
        self.top + self.height
    }

    pub(super) fn intersects(&self, other: &Self) -> bool {
        self.left < other.right()
            && other.left < self.right()
            && self.top < other.bottom()
            && other.top < self.bottom()
    }
}

/// Pixels per unit. Only the game's client height matters; the Windows display
/// scale never takes part.
pub(super) fn unit_scale(client: &Rect) -> f64 {
    f64::from(client.height) / UNITS_PER_HEIGHT
}

pub(super) fn place(client: &Rect, position: &FloatButtonPosition, units: f64) -> Rect {
    let scale = unit_scale(client);
    let size = (units * scale).round() as i32;
    let left = position.anchor * f64::from(client.width) + position.offset_x * scale;
    let top = position.offset_y * scale;
    Rect {
        left: client.left + inside(left.round() as i32, client.width - size),
        top: client.top + inside(top.round() as i32, client.height - size),
        width: size,
        height: size,
    }
}

/// The pin that puts a button of this size at a screen point, stopping at the
/// edge of the game window.
fn position_at(client: &Rect, left: i32, top: i32, size: i32) -> FloatButtonPosition {
    let scale = unit_scale(client);
    let left = f64::from(inside(left - client.left, client.width - size));
    let top = f64::from(inside(top - client.top, client.height - size));
    let width = f64::from(client.width);
    let middle = (left + f64::from(size) / 2.0) / width;
    let anchor = if middle < 1.0 / 3.0 {
        0.0
    } else if middle > 2.0 / 3.0 {
        1.0
    } else {
        0.5
    };
    FloatButtonPosition {
        anchor,
        offset_x: (left - anchor * width) / scale,
        offset_y: top / scale,
    }
}

fn inside(value: i32, room: i32) -> i32 {
    value.min(room).max(0)
}

/// Below the button; above it or further left when that does not fit.
pub(super) fn tip_origin(client: &Rect, button: &Rect, width: i32, height: i32) -> (i32, i32) {
    let gap = (button.width / 12).max(4);
    let below = button.bottom() + gap;
    let top = if below + height > client.bottom() {
        (button.top - gap - height).max(client.top)
    } else {
        below
    };
    let left = button.left.min(client.right() - width).max(client.left);
    (left, top)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Frame {
    Normal,
    Pressed,
    Hover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Tip {
    Idle { auto_followers: bool },
    PressAgain,
    Running,
    Moving,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Face {
    pub confirm: bool,
    pub frame: Frame,
    pub moving: bool,
    pub tip: Option<Tip>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Click {
    Armed,
    Fire,
    CoolingDown,
    WorkflowRunning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RightClick {
    StartedMoving,
    Pinned,
}

struct Moving {
    /// Cursor offset inside the button while the left button is held.
    grab: Option<(i32, i32)>,
    touched_at: u64,
}

#[derive(Default)]
pub(super) struct Interaction {
    pub position: FloatButtonPosition,
    hover: bool,
    pressed: bool,
    right_pressed: bool,
    armed_at: Option<u64>,
    fired_at: Option<u64>,
    moving: Option<Moving>,
}

impl Interaction {
    pub(super) fn new(position: FloatButtonPosition) -> Self {
        Self {
            position,
            ..Self::default()
        }
    }

    pub(super) fn is_moving(&self) -> bool {
        self.moving.is_some()
    }

    pub(super) fn is_dragging(&self) -> bool {
        self.moving
            .as_ref()
            .is_some_and(|moving| moving.grab.is_some())
    }

    fn armed(&self, now: u64) -> bool {
        self.armed_at
            .is_some_and(|at| now.saturating_sub(at) < ARM_MS)
    }

    fn cooling(&self, now: u64) -> bool {
        self.fired_at
            .is_some_and(|at| now.saturating_sub(at) < COOLDOWN_MS)
    }

    /// Returns whether the cursor just arrived and leaving must be tracked.
    pub(super) fn pointer_entered(&mut self) -> bool {
        !std::mem::replace(&mut self.hover, true)
    }

    pub(super) fn pointer_left(&mut self) {
        self.hover = false;
        self.pressed = false;
        self.right_pressed = false;
    }

    /// Returns whether a drag started and the mouse must be captured.
    pub(super) fn left_down(&mut self, now: u64, cursor: (i32, i32), button: &Rect) -> bool {
        match self.moving.as_mut() {
            Some(moving) => {
                moving.grab = Some((cursor.0 - button.left, cursor.1 - button.top));
                moving.touched_at = now;
                true
            }
            None => {
                self.pressed = true;
                false
            }
        }
    }

    /// Returns whether the button followed the cursor.
    pub(super) fn dragged(
        &mut self,
        now: u64,
        cursor: (i32, i32),
        client: &Rect,
        size: i32,
    ) -> bool {
        let Some(moving) = self.moving.as_mut() else {
            return false;
        };
        let Some(grab) = moving.grab else {
            return false;
        };
        moving.touched_at = now;
        self.position = position_at(client, cursor.0 - grab.0, cursor.1 - grab.1, size);
        true
    }

    /// Also covers losing the mouse capture in the middle of a drag.
    pub(super) fn drag_ended(&mut self, now: u64) {
        if let Some(moving) = self.moving.as_mut() {
            if moving.grab.take().is_some() {
                moving.touched_at = now;
            }
        }
    }

    pub(super) fn left_up(&mut self, now: u64, workflow_running: bool) -> Option<Click> {
        if self.is_moving() {
            self.drag_ended(now);
            return None;
        }
        if !std::mem::take(&mut self.pressed) || !self.hover {
            return None;
        }
        Some(if self.cooling(now) {
            Click::CoolingDown
        } else if workflow_running {
            self.armed_at = None;
            Click::WorkflowRunning
        } else if self.armed(now) {
            self.armed_at = None;
            self.fired_at = Some(now);
            Click::Fire
        } else {
            self.armed_at = Some(now);
            Click::Armed
        })
    }

    pub(super) fn right_down(&mut self) {
        self.right_pressed = true;
    }

    /// Only a right click that also began on the button counts, so releasing a
    /// skill's mouse button above it does nothing.
    pub(super) fn right_up(&mut self, now: u64) -> Option<RightClick> {
        if !std::mem::take(&mut self.right_pressed) {
            return None;
        }
        if self.moving.take().is_some() {
            return Some(RightClick::Pinned);
        }
        self.pressed = false;
        self.armed_at = None;
        self.moving = Some(Moving {
            grab: None,
            touched_at: now,
        });
        Some(RightClick::StartedMoving)
    }

    /// Leaves move mode at the current place; false when already pinned.
    pub(super) fn pin(&mut self) -> bool {
        self.moving.take().is_some()
    }

    pub(super) fn move_timed_out(&self, now: u64) -> bool {
        self.moving.as_ref().is_some_and(|moving| {
            moving.grab.is_none() && now.saturating_sub(moving.touched_at) > MOVE_IDLE_MS
        })
    }

    pub(super) fn hidden(&mut self) {
        self.pointer_left();
        self.armed_at = None;
    }

    pub(super) fn face(&self, now: u64, workflow_running: bool, auto_followers: bool) -> Face {
        if self.is_moving() {
            return Face {
                confirm: false,
                frame: Frame::Hover,
                moving: true,
                tip: Some(Tip::Moving),
            };
        }
        let running = workflow_running || self.cooling(now);
        let armed = self.armed(now);
        Face {
            confirm: running || armed,
            frame: match (self.hover, self.pressed) {
                (true, true) => Frame::Pressed,
                (true, false) => Frame::Hover,
                _ => Frame::Normal,
            },
            moving: false,
            tip: self.hover.then_some(if running {
                Tip::Running
            } else if armed {
                Tip::PressAgain
            } else {
                Tip::Idle { auto_followers }
            }),
        }
    }
}

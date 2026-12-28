//! Moving a panel that normally lets every click through, free of Win32 calls.
//!
//! There are two ways to move it. In the game, holding exactly Ctrl+Alt over
//! the panel makes it clickable; a right click starts moving and the next one
//! pins it, as do 15 idle seconds. From the settings it can be unlocked, which
//! lasts until it is locked there or right-clicked.

use super::geometry::Rect;
use super::Language;

pub(crate) const MOVE_IDLE_MS: u64 = 15_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Keys {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tip {
    RightClickToMove,
    DragThenRightClick,
    DragThenLock,
}

impl Tip {
    pub(crate) fn text(self, language: Language) -> &'static str {
        language.choose(match self {
            Self::RightClickToMove => [
                "按右鍵可以移動位置",
                "按右键可以移动位置",
                "Right-click to move",
            ],
            Self::DragThenRightClick => [
                "拖到想要的位置\n再按一次右鍵固定",
                "拖到想要的位置\n再按一次右键固定",
                "Drag it where you want\nRight-click again to pin",
            ],
            Self::DragThenLock => [
                "拖到想要的位置\n按右鍵或勾選「鎖定位置」固定",
                "拖到想要的位置\n按右键或勾选“锁定位置”固定",
                "Drag it where you want\nRight-click or turn on Lock position to pin",
            ],
        })
    }
}

struct Moving {
    /// The right click that started moving has not been released yet.
    entering: bool,
    touched_at: u64,
}

struct Grab {
    /// Cursor offset from the reference point of the panel.
    offset: (i32, i32),
    /// The part of the panel's width left of the reference point. The text
    /// changes while dragging, so the pinned edge must stay under the cursor.
    reference: f64,
    cursor: (i32, i32),
}

#[derive(Default)]
pub(crate) struct Mover {
    unlocked: bool,
    ready: bool,
    moving: Option<Moving>,
    grab: Option<Grab>,
    right_pressed: bool,
}

impl Mover {
    pub(crate) fn is_unlocked(&self) -> bool {
        self.unlocked
    }

    #[cfg(test)]
    pub(crate) fn is_moving(&self) -> bool {
        self.moving.is_some()
    }

    pub(crate) fn is_dragging(&self) -> bool {
        self.grab.is_some()
    }

    /// Whether the panel must stop the mouse and look movable.
    pub(crate) fn is_clickable(&self) -> bool {
        self.ready || self.moving.is_some() || self.unlocked
    }

    pub(crate) fn tip(&self) -> Option<Tip> {
        if self.moving.is_some() {
            Some(Tip::DragThenRightClick)
        } else if self.unlocked {
            Some(Tip::DragThenLock)
        } else {
            self.ready.then_some(Tip::RightClickToMove)
        }
    }

    /// Follows the settings; returns whether the panel was just pinned.
    pub(crate) fn set_unlocked(&mut self, unlocked: bool) -> bool {
        if self.unlocked == unlocked {
            return false;
        }
        self.unlocked = unlocked;
        self.moving = None;
        self.grab = None;
        !unlocked
    }

    /// `panel` is where the panel is shown now, if it is.
    pub(crate) fn look(&mut self, keys: Keys, cursor: (i32, i32), panel: Option<Rect>) {
        self.ready = self.moving.is_none()
            && !self.unlocked
            && keys.ctrl
            && keys.alt
            && !keys.shift
            && panel.is_some_and(|panel| panel.contains(cursor));
    }

    /// Returns whether moving just started.
    pub(crate) fn right_down(&mut self, now: u64) -> bool {
        self.right_pressed = true;
        if let Some(moving) = self.moving.as_mut() {
            moving.entering = false;
            return false;
        }
        if self.unlocked || !self.ready {
            return false;
        }
        self.ready = false;
        self.moving = Some(Moving {
            entering: true,
            touched_at: now,
        });
        true
    }

    /// Returns whether the panel was pinned. The release of the click that
    /// started moving does not count, nor does one that began elsewhere.
    pub(crate) fn right_up(&mut self) -> bool {
        if !std::mem::take(&mut self.right_pressed) {
            return false;
        }
        match self.moving.as_mut() {
            Some(moving) if moving.entering => {
                moving.entering = false;
                false
            }
            _ => self.pin(),
        }
    }

    /// Returns whether a drag started and the mouse must be captured.
    /// `reference` is the panel's anchor: 0 left, 0.5 centre, 1 right.
    pub(crate) fn left_down(
        &mut self,
        now: u64,
        cursor: (i32, i32),
        panel: &Rect,
        reference: f64,
    ) -> bool {
        if self.moving.is_none() && !self.unlocked {
            return false;
        }
        let at = panel.left + (f64::from(panel.width) * reference).round() as i32;
        self.grab = Some(Grab {
            offset: (cursor.0 - at, cursor.1 - panel.top),
            reference,
            cursor,
        });
        self.touch(now);
        true
    }

    /// Returns whether the panel follows this cursor position.
    pub(crate) fn drag(&mut self, now: u64, cursor: (i32, i32)) -> bool {
        let Some(grab) = self.grab.as_mut() else {
            return false;
        };
        grab.cursor = cursor;
        self.touch(now);
        true
    }

    /// Where a panel of this width belongs while it is being dragged.
    pub(crate) fn dragged_to(&self, width: i32) -> Option<(i32, i32)> {
        self.grab.as_ref().map(|grab| {
            let left = (f64::from(width) * grab.reference).round() as i32;
            (
                grab.cursor.0 - grab.offset.0 - left,
                grab.cursor.1 - grab.offset.1,
            )
        })
    }

    /// Returns whether a drag ended, by release or by losing the capture.
    pub(crate) fn drag_ended(&mut self, now: u64) -> bool {
        let ended = self.grab.take().is_some();
        if ended {
            self.touch(now);
        }
        ended
    }

    /// Whether moving in the game was left alone for too long.
    pub(crate) fn timed_out(&self, now: u64) -> bool {
        self.grab.is_none()
            && self
                .moving
                .as_ref()
                .is_some_and(|moving| now.saturating_sub(moving.touched_at) > MOVE_IDLE_MS)
    }

    /// Ends both kinds of moving; returns whether there was one.
    pub(crate) fn pin(&mut self) -> bool {
        self.grab = None;
        let moving = self.moving.take().is_some();
        let unlocked = std::mem::take(&mut self.unlocked);
        moving || unlocked
    }

    /// The panel disappears: moving in the game ends, unlocking stays.
    /// Returns whether the panel was pinned.
    pub(crate) fn hidden(&mut self) -> bool {
        self.ready = false;
        self.right_pressed = false;
        let dragging = self.grab.take().is_some();
        self.moving.take().is_some() || dragging
    }

    fn touch(&mut self, now: u64) {
        if let Some(moving) = self.moving.as_mut() {
            moving.touched_at = now;
        }
    }
}

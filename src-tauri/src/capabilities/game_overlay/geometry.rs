//! Rectangles in physical screen pixels, shared by everything drawn on a game.

/// Physical screen pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub(crate) fn right(&self) -> i32 {
        self.left + self.width
    }

    pub(crate) fn bottom(&self) -> i32 {
        self.top + self.height
    }

    pub(crate) fn contains(&self, (x, y): (i32, i32)) -> bool {
        (self.left..self.right()).contains(&x) && (self.top..self.bottom()).contains(&y)
    }

    pub(crate) fn intersects(&self, other: &Self) -> bool {
        self.left < other.right()
            && other.left < self.right()
            && self.top < other.bottom()
            && other.top < self.bottom()
    }
}

/// Stops at both edges; what is larger than its room starts at the first one.
pub(crate) fn inside(value: i32, room: i32) -> i32 {
    value.min(room).max(0)
}

/// Below the panel; above it or further left when that does not fit.
pub(crate) fn tip_origin(
    client: &Rect,
    panel: &Rect,
    gap: i32,
    width: i32,
    height: i32,
) -> (i32, i32) {
    let below = panel.bottom() + gap;
    let top = if below + height > client.bottom() {
        (panel.top - gap - height).max(client.top)
    } else {
        below
    };
    let left = panel.left.min(client.right() - width).max(client.left);
    (left, top)
}

//! Where the panel sits on a game window, in pixels of a window whose client
//! area is 2018 high.

use crate::capabilities::game_overlay::geometry::{inside, Rect};
use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Base {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Place {
    /// Which edge of the panel stays when skills are added.
    pub right_edge: bool,
    /// What the horizontal distance is measured from: a side of the window,
    /// or its middle, where a positive distance lies to the right.
    pub base: Base,
    pub bottom: bool,
    pub x: f64,
    pub y: f64,
    pub extra: Map<String, Value>,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            right_edge: true,
            base: Base::Center,
            bottom: true,
            x: 225.0,
            y: 375.0,
            extra: Map::new(),
        }
    }
}

impl Place {
    /// Never reaches beyond the client area.
    pub(super) fn on(&self, client: &Rect, width: i32, height: i32, scale: f64) -> Rect {
        let room = f64::from(client.width);
        let edge = match self.base {
            Base::Left => self.x * scale,
            Base::Center => room / 2.0 + self.x * scale,
            Base::Right => room - self.x * scale,
        };
        let left = if self.right_edge {
            edge - f64::from(width)
        } else {
            edge
        };
        let down = (self.y * scale).round_ties_even() as i32;
        let top = if self.bottom {
            client.height - down - height
        } else {
            down
        };
        Rect {
            left: client.left + inside(left.round_ties_even() as i32, client.width - width),
            top: client.top + inside(top, client.height - height),
            width,
            height,
        }
    }

    /// Remembers a panel that was dragged to a place on the screen.
    pub(super) fn at(client: &Rect, panel: &Rect, scale: f64) -> Self {
        let left = inside(panel.left - client.left, client.width - panel.width);
        let top = inside(panel.top - client.top, client.height - panel.height);
        let width = f64::from(client.width);
        let middle = (f64::from(left) + f64::from(panel.width) / 2.0) / width;
        let right_edge = middle > 0.5;
        let edge = f64::from(if right_edge { left + panel.width } else { left });
        let (base, x) = if (1.0 / 3.0..=2.0 / 3.0).contains(&middle) {
            (Base::Center, edge - width / 2.0)
        } else if right_edge {
            (Base::Right, width - edge)
        } else {
            (Base::Left, edge)
        };
        let bottom =
            f64::from(top) + f64::from(panel.height) / 2.0 > f64::from(client.height) / 2.0;
        let y = if bottom {
            client.height - top - panel.height
        } else {
            top
        };
        Self {
            right_edge,
            base,
            bottom,
            x: x / scale,
            y: f64::from(y) / scale,
            extra: Map::new(),
        }
    }

    pub(super) fn from_value(value: &Value) -> Option<Self> {
        let mut fields = value.as_object()?.clone();
        let default = Self::default();
        let mut word = |name: &str| {
            fields
                .remove(name)
                .and_then(|value| value.as_str().map(str::to_string))
        };
        let right_edge = word("h").map_or(default.right_edge, |side| side != "left");
        let base = match word("base").as_deref() {
            Some("left") => Base::Left,
            Some("right") => Base::Right,
            Some("center") => Base::Center,
            // Without a base the distance belongs to the edge that stays.
            _ if fields.contains_key("x") && value.get("h").is_some() => {
                if right_edge {
                    Base::Right
                } else {
                    Base::Left
                }
            }
            _ => default.base,
        };
        let bottom = value
            .get("v")
            .and_then(Value::as_str)
            .map_or(default.bottom, |side| side != "top");
        fields.remove("v");
        let mut number = |name: &str, default: f64| {
            fields
                .remove(name)
                .and_then(|value| value.as_f64())
                .filter(|value| value.is_finite())
                .unwrap_or(default)
        };
        let (x, y) = (number("x", default.x), number("y", default.y));
        Some(Self {
            right_edge,
            base,
            bottom,
            x,
            y,
            extra: fields,
        })
    }

    pub(super) fn to_value(&self) -> Value {
        let mut fields = self.extra.clone();
        let mut set = |name: &str, value: Value| fields.insert(name.to_string(), value);
        set("h", if self.right_edge { "right" } else { "left" }.into());
        set(
            "base",
            match self.base {
                Base::Left => "left",
                Base::Center => "center",
                Base::Right => "right",
            }
            .into(),
        );
        set("v", if self.bottom { "bottom" } else { "top" }.into());
        // Fine enough to find the same pixel again.
        let tidy = |value: f64| (value * 1000.0).round() / 1000.0;
        set("x", tidy(self.x).into());
        set("y", tidy(self.y).into());
        Value::Object(fields)
    }
}

use device_core::{input::contact::Point, layout::PANEL};

/// Turns a position in the axes of the capacitive controller into a point of the panel.
///
/// The controller counts both axes backward on this board.
/// A position past the panel yields no point.
#[must_use]
pub const fn point(x: u16, y: u16) -> Option<Point> {
    let last = PANEL.diameter - 1;
    if x > last || y > last {
        return None;
    }
    Some(Point {
        x: last - x,
        y: last - y,
    })
}

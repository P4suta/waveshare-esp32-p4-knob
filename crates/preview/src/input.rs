use crate::board::Turn;
use device_core::input::contact::Point;
use device_ui::canvas::SIDE;

/// How far the wheel moves for one detent, in the units of the window.
pub const WHEEL_PER_DETENT: f32 = 1.0;
/// The most detents that one update of the window turns.
pub const MOST_DETENTS: u32 = 4;
/// The most time that one update of the window lets the bench clock catch up, in microseconds.
pub const MOST_CATCH_UP_US: u64 = 100_000;

/// Gathers wheel movement into whole detents.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Wheel {
    rest: f32,
}

impl Wheel {
    /// Adds a wheel movement and returns the whole detents that it completes.
    ///
    /// A movement up turns the knob clockwise.
    /// A movement past the most detents of one update loses its surplus, so a flick ends at once.
    pub fn turn(&mut self, movement: f32) -> Option<(Turn, u32)> {
        if !movement.is_finite() {
            self.rest = 0.0;
            return None;
        }
        self.rest += movement;
        let whole = (self.rest.abs() / WHEEL_PER_DETENT).floor();
        if whole < 1.0 {
            return None;
        }
        let turn = if self.rest > 0.0 {
            Turn::Clockwise
        } else {
            Turn::Counterclockwise
        };
        self.rest -= whole.copysign(self.rest) * WHEEL_PER_DETENT;
        Some((turn, (whole as u32).min(MOST_DETENTS)))
    }
}

/// The panel point under a position of the window, which shows one panel pixel per unit.
#[must_use]
pub fn point(x: f32, y: f32) -> Option<Point> {
    let side = f32::from(SIDE);
    let axis = |value: f32| (value >= 0.0 && value < side).then_some(value as u16);
    Some(Point {
        x: axis(x)?,
        y: axis(y)?,
    })
}

/// How far the bench clock moves in one update of the window, from its time to the time that the wall clock asks for.
#[must_use]
pub const fn catch_up_us(bench_us: u64, wanted_us: u64) -> u64 {
    let behind = wanted_us.saturating_sub(bench_us);
    if behind > MOST_CATCH_UP_US {
        MOST_CATCH_UP_US
    } else {
        behind
    }
}

use device_core::input::contact::Point;

use crate::canvas::SIDE;

/// A length or a coordinate in units of 1/256 pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Length(i32);

impl Length {
    /// The units in one pixel.
    pub const UNITS: i32 = 256;
    pub const ZERO: Self = Self(0);
    /// The longest length, which is 16,384 pixels, so that the square of a distance fits its integer.
    pub const LIMIT: Self = Self(1 << 22);

    const fn bounded(units: i32) -> Self {
        if units > Self::LIMIT.0 {
            Self::LIMIT
        } else if units < -Self::LIMIT.0 {
            Self(-Self::LIMIT.0)
        } else {
            Self(units)
        }
    }

    /// Whole pixels, held within the limit.
    #[must_use]
    pub const fn px(pixels: i32) -> Self {
        Self::bounded(pixels.saturating_mul(Self::UNITS))
    }

    /// Half pixels, held within the limit.
    #[must_use]
    pub const fn half_px(halves: i32) -> Self {
        Self::bounded(halves.saturating_mul(Self::UNITS / 2))
    }

    #[must_use]
    pub const fn units(self) -> i32 {
        self.0
    }
}

/// A place on the plane where pixel `(x, y)` covers the square from `(x, y)` to `(x + 1, y + 1)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub x: Length,
    pub y: Length,
}

impl Position {
    /// The middle of the round panel, where four pixels meet.
    pub const CENTER: Self = Self::px(SIDE as i32 / 2, SIDE as i32 / 2);

    /// The top left corner of a pixel.
    #[must_use]
    pub const fn px(x: i32, y: i32) -> Self {
        Self {
            x: Length::px(x),
            y: Length::px(y),
        }
    }

    /// The middle of a pixel.
    #[must_use]
    pub const fn middle_of(point: Point) -> Self {
        Self {
            x: Length::half_px(2 * point.x as i32 + 1),
            y: Length::half_px(2 * point.y as i32 + 1),
        }
    }
}

/// A direction measured clockwise from the top of the panel in 4096 steps per turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Angle(u16);

impl Angle {
    /// The steps in one turn.
    pub const TURN: u16 = 4096;
    /// The length of a direction's unit vector.
    pub const UNIT: i32 = 1 << 14;
    pub const TOP: Self = Self(0);

    /// Steps from the top, wrapped into one turn.
    #[must_use]
    pub const fn steps(steps: i32) -> Self {
        Self(steps.rem_euclid(Self::TURN as i32) as u16)
    }

    /// Degrees from the top, rounded to the nearest step and wrapped into one turn.
    #[must_use]
    pub const fn degrees(degrees: i32) -> Self {
        Self::steps(steps_of(degrees.rem_euclid(DEGREES)))
    }

    #[must_use]
    pub const fn value(self) -> u16 {
        self.0
    }

    /// The unit vector of the direction as its parts across and down the panel.
    #[must_use]
    pub const fn direction(self) -> (i32, i32) {
        let within = self.0 as usize % QUARTER;
        let (rise, run) = (SINES[within] as i32, SINES[QUARTER - within] as i32);
        match self.0 as usize / QUARTER {
            0 => (rise, -run),
            1 => (run, rise),
            2 => (-rise, run),
            _ => (-run, -rise),
        }
    }

    /// The direction after a clockwise sweep.
    #[must_use]
    pub const fn after(self, sweep: Sweep) -> Self {
        Self::steps(self.0 as i32 + sweep.0 as i32)
    }
}

const DEGREES: i32 = 360;
const QUARTER: usize = Angle::TURN as usize / 4;
const SINES: [u16; QUARTER + 1] = sines();

/// Converts degrees within one turn to the nearest step.
const fn steps_of(degrees: i32) -> i32 {
    (degrees * Angle::TURN as i32 + DEGREES / 2) / DEGREES
}

/// Sums the sine series for each step of a quarter turn in units of [`Angle::UNIT`].
const fn sines() -> [u16; QUARTER + 1] {
    let mut table = [0; QUARTER + 1];
    let mut step = 0;
    while step <= QUARTER {
        let turn = core::f64::consts::FRAC_PI_2 * step as f64 / QUARTER as f64;
        let (mut term, mut sum, mut order) = (turn, turn, 1.0);
        while order < 25.0 {
            term = -term * turn * turn / ((order + 1.0) * (order + 2.0));
            sum += term;
            order += 2.0;
        }
        table[step] = (sum * Angle::UNIT as f64 + 0.5) as u16;
        step += 1;
    }
    table
}

/// A clockwise share of a turn, up to the whole turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sweep(u16);

impl Sweep {
    pub const NONE: Self = Self(0);
    pub const TURN: Self = Self(Angle::TURN);

    /// Steps of 1/4096 turn, held between none and the whole turn.
    #[must_use]
    pub const fn steps(steps: i32) -> Self {
        if steps <= 0 {
            Self::NONE
        } else if steps >= Angle::TURN as i32 {
            Self::TURN
        } else {
            Self(steps as u16)
        }
    }

    /// Degrees, rounded to the nearest step and held between none and the whole turn.
    #[must_use]
    pub const fn degrees(degrees: i32) -> Self {
        if degrees <= 0 {
            Self::NONE
        } else if degrees >= DEGREES {
            Self::TURN
        } else {
            Self::steps(steps_of(degrees))
        }
    }

    #[must_use]
    pub const fn value(self) -> u16 {
        self.0
    }
}

/// A box with sides along the pixel grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rectangle {
    pub left: Length,
    pub top: Length,
    pub width: Length,
    pub height: Length,
}

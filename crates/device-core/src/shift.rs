//! The offset of the whole frame that spreads the wear of still content over its neighbors.

/// An offset of the frame in panel pixels, which takes the points of [`Shift::PATH`] alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shift {
    x: i8,
    y: i8,
}

impl Shift {
    /// No offset.
    pub const MIDDLE: Self = Self { x: 0, y: 0 };
    /// How long one offset holds.
    pub const STEP_US: u64 = 60_000_000;
    /// The offsets in the order that they follow each other, from the middle around both rings and back.
    ///
    /// The path takes each point within 2 px of the middle once, and each step moves each axis by 1 px at most.
    pub const PATH: [Self; 25] = [
        Self::at(0, 0),
        Self::at(1, 0),
        Self::at(2, 0),
        Self::at(2, 1),
        Self::at(2, 2),
        Self::at(1, 2),
        Self::at(0, 2),
        Self::at(-1, 2),
        Self::at(-2, 2),
        Self::at(-2, 1),
        Self::at(-2, 0),
        Self::at(-2, -1),
        Self::at(-2, -2),
        Self::at(-1, -2),
        Self::at(0, -2),
        Self::at(1, -2),
        Self::at(2, -2),
        Self::at(2, -1),
        Self::at(1, -1),
        Self::at(0, -1),
        Self::at(-1, -1),
        Self::at(-1, 0),
        Self::at(-1, 1),
        Self::at(0, 1),
        Self::at(1, 1),
    ];

    const fn at(x: i8, y: i8) -> Self {
        Self { x, y }
    }

    /// The offset after a forward time, which steps once in each [`Shift::STEP_US`] along [`Shift::PATH`].
    #[must_use]
    pub fn after(forward_us: u64) -> Self {
        let steps = forward_us / Self::STEP_US;
        u64::try_from(Self::PATH.len())
            .ok()
            .and_then(|length| usize::try_from(steps % length).ok())
            .and_then(|index| Self::PATH.get(index))
            .copied()
            .unwrap_or(Self::MIDDLE)
    }

    /// The columns that the frame moves to the right.
    #[must_use]
    pub const fn x(self) -> i8 {
        self.x
    }

    /// The rows that the frame moves down.
    #[must_use]
    pub const fn y(self) -> i8 {
        self.y
    }
}

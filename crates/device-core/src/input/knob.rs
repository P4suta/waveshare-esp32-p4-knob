use crate::time::Micros;

/// Both direction switches at one instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnobSample {
    pub at: Micros,
    pub clockwise_closed: bool,
    pub counterclockwise_closed: bool,
}

/// One detent of rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnobStep {
    Clockwise,
    Counterclockwise,
}

/// The durations that separate a detent from contact bounce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnobTiming {
    /// How long a level has to hold before the decoder accepts it.
    pub hold_us: u32,
    /// The shortest time between two steps.
    pub spacing_us: u32,
    /// The longest time that one pair of samples adds to a hold.
    pub longest_gap_us: u32,
}

/// Closures that produced no step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rejections {
    pub too_soon: u32,
    pub both_closed: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Switch {
    accepted_closed: bool,
    raw_closed: bool,
    stable_us: u32,
}

impl Switch {
    const fn resting(closed: bool) -> Self {
        Self {
            accepted_closed: closed,
            raw_closed: closed,
            stable_us: 0,
        }
    }

    /// Takes one raw level and reports whether the switch became accepted as closed.
    const fn advance(self, raw_closed: bool, credit_us: u32, hold_us: u32) -> (Self, bool) {
        let stable_us = if raw_closed == self.raw_closed {
            self.stable_us.saturating_add(credit_us)
        } else {
            0
        };
        let accepts = raw_closed != self.accepted_closed && stable_us >= hold_us;
        let next = Self {
            accepted_closed: if accepts {
                raw_closed
            } else {
                self.accepted_closed
            },
            raw_closed,
            stable_us,
        };
        (next, accepts && raw_closed)
    }
}

/// Decides knob steps from timestamped switch samples.
///
/// Elapsed time is the sum of forward differences between consecutive samples, so a timestamp that moves backward adds none.
/// One pair of samples adds at most `longest_gap_us` to a hold, so a clock that leaps forward can't complete a bounce.
/// The adapter has to sample faster than that gap while a level settles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnobDecoder {
    timing: KnobTiming,
    previous_at: Option<Micros>,
    clockwise: Switch,
    counterclockwise: Switch,
    since_step_us: u64,
    rejections: Rejections,
}

impl KnobDecoder {
    #[must_use]
    pub const fn new(timing: KnobTiming) -> Self {
        Self {
            timing,
            previous_at: None,
            clockwise: Switch::resting(false),
            counterclockwise: Switch::resting(false),
            since_step_us: u64::MAX,
            rejections: Rejections {
                too_soon: 0,
                both_closed: 0,
            },
        }
    }

    /// Takes one sample and returns the step that it completes.
    ///
    /// The first sample sets the resting levels and completes nothing.
    #[must_use]
    pub fn sample(mut self, sample: KnobSample) -> (Self, Option<KnobStep>) {
        let Some(previous_at) = self.previous_at.replace(sample.at) else {
            self.clockwise = Switch::resting(sample.clockwise_closed);
            self.counterclockwise = Switch::resting(sample.counterclockwise_closed);
            return (self, None);
        };
        let forward_us = sample.at.forward_since(previous_at);
        let credit_us = u32::try_from(forward_us)
            .unwrap_or(u32::MAX)
            .min(self.timing.longest_gap_us);
        self.since_step_us = self.since_step_us.saturating_add(forward_us);

        let clockwise_was_closed = self.clockwise.accepted_closed;
        let counterclockwise_was_closed = self.counterclockwise.accepted_closed;
        let (clockwise, clockwise_closes) =
            self.clockwise
                .advance(sample.clockwise_closed, credit_us, self.timing.hold_us);
        let (counterclockwise, counterclockwise_closes) = self.counterclockwise.advance(
            sample.counterclockwise_closed,
            credit_us,
            self.timing.hold_us,
        );
        self.clockwise = clockwise;
        self.counterclockwise = counterclockwise;

        let candidate = match (clockwise_closes, counterclockwise_closes) {
            (false, false) => return (self, None),
            (true, false) if !counterclockwise_was_closed => KnobStep::Clockwise,
            (false, true) if !clockwise_was_closed => KnobStep::Counterclockwise,
            (true, true) | (true, false) | (false, true) => {
                self.rejections.both_closed = self.rejections.both_closed.saturating_add(1);
                return (self, None);
            }
        };
        if self.since_step_us < u64::from(self.timing.spacing_us) {
            self.rejections.too_soon = self.rejections.too_soon.saturating_add(1);
            return (self, None);
        }
        self.since_step_us = 0;
        (self, Some(candidate))
    }

    #[must_use]
    pub const fn rejections(self) -> Rejections {
        self.rejections
    }

    #[must_use]
    pub const fn timing(self) -> KnobTiming {
        self.timing
    }
}

use crate::{
    input::switch::{Elapsed, Switch},
    time::Micros,
};

/// Both side keys at one instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeySample {
    pub at: Micros,
    pub boot_closed: bool,
    pub power_closed: bool,
}

/// The durations that separate a key press from contact bounce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyTiming {
    /// How long a level has to hold before the decoder accepts it.
    pub hold_us: u32,
    /// The longest time that one pair of samples adds to a hold.
    pub longest_gap_us: u32,
}

/// The side keys that one sample pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Presses {
    pub boot: bool,
    pub power: bool,
}

/// Decides side key presses from timestamped samples, with the timing rules of the knob decoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SideKeys {
    timing: KeyTiming,
    previous_at: Option<Micros>,
    boot: Switch,
    power: Switch,
}

impl SideKeys {
    #[must_use]
    pub const fn new(timing: KeyTiming) -> Self {
        Self {
            timing,
            previous_at: None,
            boot: Switch::resting(false),
            power: Switch::resting(false),
        }
    }

    /// Takes one sample and returns the presses that it completes.
    ///
    /// The first sample sets the resting levels and completes nothing.
    #[must_use]
    pub fn sample(mut self, sample: KeySample) -> (Self, Presses) {
        let Some(previous_at) = self.previous_at.replace(sample.at) else {
            self.boot = Switch::resting(sample.boot_closed);
            self.power = Switch::resting(sample.power_closed);
            return (self, Presses::default());
        };
        let elapsed = Elapsed::between(previous_at, sample.at, self.timing.longest_gap_us);
        let (boot, boot_pressed) =
            self.boot
                .advance(sample.boot_closed, elapsed.credit_us, self.timing.hold_us);
        let (power, power_pressed) =
            self.power
                .advance(sample.power_closed, elapsed.credit_us, self.timing.hold_us);
        self.boot = boot;
        self.power = power;
        (
            self,
            Presses {
                boot: boot_pressed,
                power: power_pressed,
            },
        )
    }

    #[must_use]
    pub const fn timing(self) -> KeyTiming {
        self.timing
    }
}

//! The battery as the power manager states it, which the battery view shows.

/// What the charger does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charge {
    Charging,
    /// The charger finished and the battery rests full.
    Charged,
    /// The battery runs the device.
    Discharging,
    /// The charger neither charges nor finished, and the battery runs nothing.
    Idle,
}

/// The charge of a battery as a share of its capacity, from 0% to 100%.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateOfCharge(u8);

impl StateOfCharge {
    const FULL: u8 = 100;

    /// The state of charge at a percentage, or none past 100.
    #[must_use]
    pub const fn new(percent: u8) -> Option<Self> {
        if percent <= Self::FULL {
            Some(Self(percent))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn percent(self) -> u8 {
        self.0
    }
}

/// The battery as the last reading of the power manager states it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Battery {
    /// The device read no answer of the power manager.
    Unread,
    /// The power manager states no connected battery.
    Absent,
    /// A connected battery with its charge and what its charger does.
    Present {
        level: StateOfCharge,
        charge: Charge,
    },
}

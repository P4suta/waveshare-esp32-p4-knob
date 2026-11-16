//! The pages of answers that a device session reads, and the answers of the bus chips.

/// One page of answers on the diagnostics list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    /// The answers of the power manager, the motion sensor, and the real-time clock.
    Bus,
}

impl Sheet {
    /// The pages in the order of the diagnostics list.
    pub const ALL: [Self; 1] = [Self::Bus];

    /// The name that the peripheral registry gives the page.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bus => "bus",
        }
    }
}

/// What one bus chip answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer<T> {
    /// The bus task has asked nothing yet.
    Unread,
    /// The chip took no transfer.
    Silent,
    /// The identity register named another chip, with its byte.
    Foreign(u8),
    /// The values that the chip gave.
    Read(T),
}

/// The registers of the power manager that a reading takes, as the chip gave them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerRegisters {
    pub identity: u8,
    pub status_1: u8,
    pub status_2: u8,
    pub percent: u8,
}

/// The motion sensor with its identity, whether its setup held, and its last sample in counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionAnswer {
    pub identity: u8,
    pub set_up: bool,
    /// The last sample along X, Y, and Z, or none before the first sample.
    pub sample: Option<[i16; 3]>,
}

/// The real-time clock with the oscillator flag and the free byte of its last reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockAnswer {
    /// The oscillator stopped since the time was last set.
    pub stopped: bool,
    pub free_byte: u8,
}

/// The answers of the three bus chips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusAnswers {
    pub power: Answer<PowerRegisters>,
    pub motion: Answer<MotionAnswer>,
    pub clock: Answer<ClockAnswer>,
}

impl BusAnswers {
    /// The answers before the bus task asked any chip.
    pub const UNREAD: Self = Self {
        power: Answer::Unread,
        motion: Answer::Unread,
        clock: Answer::Unread,
    };
}

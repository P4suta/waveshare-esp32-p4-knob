use device_core::time::Micros;

/// Decides which samples of a group of switches an adapter queues.
///
/// A sample enters when its levels differ from the last sample that the queue took.
/// The settle samples of the board enter after that sample, so the decoder takes the levels that hold before the adapter pauses.
/// A sample that found no room counts as none, so the present levels enter once the queue has room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settle<L> {
    /// The levels of the last sample that the queue took.
    taken: Option<L>,
    /// The samples that still enter with those levels.
    owed: u32,
    settle_samples: u32,
}

impl<L: Copy + PartialEq> Settle<L> {
    /// Starts without a sample, so the first one enters.
    #[must_use]
    pub const fn new(settle_samples: u32) -> Self {
        Self {
            taken: None,
            owed: 0,
            settle_samples,
        }
    }

    /// Reports whether a sample with these levels has to enter the queue.
    #[must_use]
    pub fn due(&self, levels: L) -> bool {
        self.owed > 0 || self.taken != Some(levels)
    }

    /// Offers a sample to the queue when the sample is due, and reports what became of it.
    ///
    /// `take` puts the sample into the queue and returns whether the queue had room.
    pub fn offer(&mut self, levels: L, take: impl FnOnce() -> bool) -> Offer {
        if !self.due(levels) {
            Offer::Skipped
        } else if take() {
            self.took(levels);
            Offer::Taken
        } else {
            Offer::Lost
        }
    }

    /// Records that the queue took a sample with these levels.
    pub fn took(&mut self, levels: L) {
        self.owed = if self.taken == Some(levels) {
            self.owed.saturating_sub(1)
        } else {
            self.settle_samples
        };
        self.taken = Some(levels);
    }
}

/// What became of a sample that an adapter offered to its queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    /// The rule asked for no sample with these levels.
    Skipped,
    /// The queue took the sample.
    Taken,
    /// The queue had no room, so the sample stays due.
    Lost,
}

/// A clock that follows the timer of the chip and never moves backward.
///
/// The timer can step back by seconds while the motor spins, and the timer guard puts it back within 500 µs.
/// The clock repeats one instant at such a step and then runs on with the timer, so a decoder loses the time of one sample.
/// A forward jump of the timer by more than [`Forward::REPAIR_JUMP_US`] counts as a repair and takes back the lead that the step left.
/// A repaired step leaves no leap, and a step that stays leaves a clock that runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forward {
    /// The last reading of the timer.
    reading: Micros,
    /// How far the clock runs ahead of the timer after the steps back that no repair took back.
    ahead_us: u64,
}

impl Forward {
    /// The smallest forward jump of the timer between two readings that counts as the repair of a step.
    ///
    /// The sampler reads the timer every 500 µs, so a gap of this size between two readings means a jump of the timer.
    pub const REPAIR_JUMP_US: u64 = 100_000;

    #[must_use]
    pub const fn new() -> Self {
        Self {
            reading: Micros(0),
            ahead_us: 0,
        }
    }

    /// The reading of the timer at which the clock reaches an instant.
    ///
    /// A wait that ends at an instant of the clock has to end at this reading.
    #[must_use]
    pub const fn timer(&self, at: Micros) -> Micros {
        Micros(at.0.saturating_sub(self.ahead_us))
    }

    /// Takes a reading of the timer and gives the instant of the clock.
    ///
    /// A step back adds its size to the lead, and a repair takes back no more than its own jump, so the instant never falls.
    pub const fn at(&mut self, reading: Micros) -> Micros {
        if reading.0 < self.reading.0 {
            self.ahead_us = self.ahead_us.saturating_add(self.reading.0 - reading.0);
        } else if reading.0 - self.reading.0 > Self::REPAIR_JUMP_US {
            self.ahead_us = self.ahead_us.saturating_sub(reading.0 - self.reading.0);
        }
        self.reading = reading;
        Micros(reading.0.saturating_add(self.ahead_us))
    }

    /// Takes a reading of the timer for a wait that ends at an instant, and gives the reading at which the wait arms next.
    ///
    /// Returns none once the clock reached the instant.
    /// A wait that armed inside a step ends at the repair of the step, so the wait takes a new reading after each wake.
    pub const fn arm(&mut self, reading: Micros, at: Micros) -> Option<Micros> {
        if self.at(reading).0 >= at.0 {
            None
        } else {
            Some(self.timer(at))
        }
    }
}

impl Default for Forward {
    fn default() -> Self {
        Self::new()
    }
}

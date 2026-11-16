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

/// A clock reading that never moves backward.
///
/// The timer of the chip can step back, and the reading then repeats the furthest instant that it gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forward {
    furthest: Micros,
}

impl Forward {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            furthest: Micros(0),
        }
    }

    /// Takes a reading of the timer and gives the furthest reading so far.
    pub fn at(&mut self, raw: Micros) -> Micros {
        if raw.0 > self.furthest.0 {
            self.furthest = raw;
        }
        self.furthest
    }
}

impl Default for Forward {
    fn default() -> Self {
        Self::new()
    }
}

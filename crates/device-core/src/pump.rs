use crate::hid::{Report, ReportId};

/// Consecutive equal strokes that wait as one entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    press: Report,
    strokes: u8,
}

/// The report identifiers whose release goes out before any press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Owed(u8);

impl Owed {
    const NONE: Self = Self(0);

    const fn bit(id: ReportId) -> u8 {
        1 << id as u8
    }

    const fn with(self, id: ReportId) -> Self {
        Self(self.0 | Self::bit(id))
    }

    const fn every() -> Self {
        let mut owed = Self::NONE;
        let mut index = 0;
        while index < ReportId::ALL.len() {
            owed = owed.with(ReportId::ALL[index]);
            index += 1;
        }
        owed
    }

    /// Takes the lowest owed identifier.
    const fn take(self) -> (Self, Option<ReportId>) {
        let mut index = 0;
        while index < ReportId::ALL.len() {
            let id = ReportId::ALL[index];
            if self.0 & Self::bit(id) != 0 {
                return (Self(self.0 & !Self::bit(id)), Some(id));
            }
            index += 1;
        }
        (self, None)
    }

    const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Paces the press and release reports of one link.
///
/// A stroke is one press that the pump follows at once with the release of the same identifier.
/// Equal strokes in a row share one slot up to a limit, so a fast knob can't queue an unbounded backlog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportPump {
    longest_run: u8,
    runs: [Option<Run>; ReportPump::SLOTS],
    owed: Owed,
    dropped: u32,
}

impl ReportPump {
    /// The number of different consecutive strokes that can wait.
    pub const SLOTS: usize = 8;

    /// Creates a pump whose runs of equal strokes hold at most `longest_run` strokes.
    #[must_use]
    pub const fn new(longest_run: u8) -> Self {
        Self {
            longest_run,
            runs: [None; Self::SLOTS],
            owed: Owed::NONE,
            dropped: 0,
        }
    }

    /// Queues one press that the pump follows with its release.
    ///
    /// A release report is no stroke, and a stroke without room is dropped and counted.
    #[must_use]
    pub fn stroke(mut self, press: Report) -> Self {
        if press.is_released() {
            return self;
        }
        let waiting = self.runs.iter().flatten().count();
        let last = waiting
            .checked_sub(1)
            .and_then(|index| self.runs.get_mut(index))
            .and_then(Option::as_mut)
            .filter(|run| run.press == press);
        let queued = match last {
            Some(run) if run.strokes < self.longest_run => {
                run.strokes += 1;
                true
            }
            Some(_) => false,
            None => match self.runs.get_mut(waiting) {
                Some(slot) if self.longest_run > 0 => {
                    *slot = Some(Run { press, strokes: 1 });
                    true
                }
                Some(_) | None => false,
            },
        };
        if !queued {
            self.dropped = self.dropped.saturating_add(1);
        }
        self
    }

    /// Takes the next report for a link that is ready to send.
    #[must_use]
    pub fn next(mut self) -> (Self, Option<Report>) {
        let (owed, id) = self.owed.take();
        self.owed = owed;
        if let Some(id) = id {
            return (self, Some(Report::released(id)));
        }
        let Some(run) = self.runs[0] else {
            return (self, None);
        };
        match run.strokes.checked_sub(1) {
            Some(0) | None => {
                self.runs.rotate_left(1);
                self.runs[Self::SLOTS - 1] = None;
            }
            Some(strokes) => self.runs[0] = Some(Run { strokes, ..run }),
        }
        self.owed = self.owed.with(run.press.id());
        (self, Some(run.press))
    }

    /// Reports whether no stroke waits and no release is owed.
    #[must_use]
    pub const fn is_idle(self) -> bool {
        self.owed.is_empty() && self.runs[0].is_none()
    }

    /// The strokes that found no room.
    #[must_use]
    pub const fn dropped(self) -> u32 {
        self.dropped
    }

    /// Owes the release of every report identifier ahead of the waiting strokes.
    #[must_use]
    pub const fn release_all(mut self) -> Self {
        self.owed = Owed::every();
        self
    }

    /// Forgets every waiting stroke and every owed release, as a lost link does.
    #[must_use]
    pub const fn reset(mut self) -> Self {
        self.runs = [None; Self::SLOTS];
        self.owed = Owed::NONE;
        self
    }

    #[must_use]
    pub const fn longest_run(self) -> u8 {
        self.longest_run
    }
}

use crate::hid::{Report, ReportId};

/// Consecutive equal strokes that wait as one entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    press: Report,
    strokes: u8,
}

/// Paces the press and release reports of one link.
///
/// A stroke is one press that the pump follows at once with the release of the same identifier.
/// Equal strokes in a row share one slot up to a limit, so a fast knob can't queue an unbounded backlog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportPump {
    longest_run: u8,
    runs: [Option<Run>; ReportPump::SLOTS],
    owed: Option<ReportId>,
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
            owed: None,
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
        if let Some(id) = self.owed.take() {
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
        self.owed = Some(run.press.id());
        (self, Some(run.press))
    }

    /// Reports whether no stroke waits and no release is owed.
    #[must_use]
    pub const fn is_idle(self) -> bool {
        self.owed.is_none() && self.runs[0].is_none()
    }

    /// The strokes that found no room.
    #[must_use]
    pub const fn dropped(self) -> u32 {
        self.dropped
    }

    /// Forgets every waiting stroke and an owed release, as a lost link does.
    #[must_use]
    pub const fn reset(mut self) -> Self {
        self.runs = [None; Self::SLOTS];
        self.owed = None;
        self
    }

    #[must_use]
    pub const fn longest_run(self) -> u8 {
        self.longest_run
    }
}

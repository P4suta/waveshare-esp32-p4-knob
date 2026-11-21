use crate::hid::{KeyCode, KeyboardReport, Modifiers, Report, ReportId};

/// Consecutive equal strokes that wait as one entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    press: Report,
    strokes: u8,
    /// The modifiers of a hold, which stay down after each stroke of the run.
    kept: Modifiers,
    /// The hold ends with the last stroke of the run.
    ends: bool,
}

/// The report identifiers whose release goes out before any press, with one flag for each identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Owed([bool; ReportId::ALL.len()]);

impl Owed {
    const NONE: Self = Self([false; ReportId::ALL.len()]);
    const EVERY: Self = Self([true; ReportId::ALL.len()]);

    /// The place of the flag of an identifier, in the order of [`ReportId::ALL`].
    const fn place(id: ReportId) -> usize {
        match id {
            ReportId::Keyboard => 0,
            ReportId::Consumer => 1,
            ReportId::Pointer => 2,
        }
    }

    /// Owes the release of an identifier, which stays owed once if it already was.
    const fn with(mut self, id: ReportId) -> Self {
        self.0[Self::place(id)] = true;
        self
    }

    const fn holds(self, id: ReportId) -> bool {
        self.0[Self::place(id)]
    }

    /// Takes the lowest owed identifier.
    const fn take(mut self) -> (Self, Option<ReportId>) {
        let mut rest: &[ReportId] = &ReportId::ALL;
        while let [id, later @ ..] = rest {
            if self.holds(*id) {
                self.0[Self::place(*id)] = false;
                return (self, Some(*id));
            }
            rest = later;
        }
        (self, None)
    }

    const fn is_empty(self) -> bool {
        let mut rest: &[bool] = &self.0;
        while let [owed, later @ ..] = rest {
            if *owed {
                return false;
            }
            rest = later;
        }
        true
    }
}

/// Paces the press and release reports of one link.
///
/// A stroke is one press that the pump follows at once with a report that lifts its key.
/// Equal strokes in a row share one slot up to a limit, so a fast knob can't queue an unbounded backlog.
/// A hold keeps its modifiers down between its strokes.
/// The modifiers go up after the strokes of the hold that wait and before any report of another stroke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportPump {
    longest_run: u8,
    runs: [Option<Run>; ReportPump::SLOTS],
    owed: Owed,
    /// The modifiers that the owed keyboard report keeps down.
    owed_kept: Modifiers,
    /// The modifiers that the last keyboard report without a key left down.
    down: Modifiers,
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
            owed_kept: Modifiers::NONE,
            down: Modifiers::NONE,
            dropped: 0,
        }
    }

    /// Queues one press that the pump follows with its release.
    ///
    /// The stroke ends a hold first.
    /// A release report is no stroke, and the pump drops and counts a stroke without room.
    #[must_use]
    pub fn stroke(self, press: Report) -> Self {
        if press.is_released() {
            return self;
        }
        self.let_go().queue(press, Modifiers::NONE).0
    }

    /// Queues one stroke of a hold, whose modifiers stay down after its key goes up.
    ///
    /// The first stroke of a hold sends its modifiers alone before its key.
    /// A stroke with other modifiers than the hold ends that hold and begins its own.
    /// Returns whether the stroke found room, and the pump drops and counts a stroke without room.
    #[must_use]
    pub fn held_stroke(self, modifiers: Modifiers, key: KeyCode) -> (Self, bool) {
        let press = Report::Keyboard(KeyboardReport::stroke(modifiers, key));
        if self.held() == modifiers {
            self.queue(press, modifiers)
        } else {
            self.let_go().queue(press, modifiers)
        }
    }

    /// Ends the hold, so its modifiers go up after its strokes that wait.
    #[must_use]
    pub fn let_go(mut self) -> Self {
        if let Some(run) = self.last_waiting() {
            run.ends = run.kept != Modifiers::NONE;
        } else if self.owed.holds(ReportId::Keyboard) {
            self.owed_kept = Modifiers::NONE;
        } else if self.down != Modifiers::NONE {
            self.owed = self.owed.with(ReportId::Keyboard);
        }
        self
    }

    /// Takes the next report for a link that can send.
    #[must_use]
    pub fn next(mut self) -> (Self, Option<Report>) {
        let (owed, id) = self.owed.take();
        self.owed = owed;
        if let Some(id) = id {
            if id != ReportId::Keyboard {
                return (self, Some(Report::released(id)));
            }
            self.down = self.owed_kept;
            self.owed_kept = Modifiers::NONE;
            return (self, Some(Self::alone(self.down)));
        }
        let Some(run) = self.runs[0] else {
            return (self, None);
        };
        if run.kept != Modifiers::NONE && self.down != run.kept {
            self.down = run.kept;
            return (self, Some(Self::alone(run.kept)));
        }
        let last = match run.strokes.checked_sub(1) {
            Some(0) | None => {
                self.runs.rotate_left(1);
                self.runs[Self::SLOTS - 1] = None;
                true
            }
            Some(strokes) => {
                self.runs[0] = Some(Run { strokes, ..run });
                false
            }
        };
        self.owed = self.owed.with(run.press.id());
        if run.press.id() == ReportId::Keyboard {
            self.owed_kept = if run.ends && last {
                Modifiers::NONE
            } else {
                run.kept
            };
        }
        (self, Some(run.press))
    }

    /// Reports whether no stroke waits and the pump owes no release.
    #[must_use]
    pub const fn is_idle(self) -> bool {
        self.owed.is_empty() && self.runs[0].is_none()
    }

    /// The strokes that found no room.
    #[must_use]
    pub const fn dropped(self) -> u32 {
        self.dropped
    }

    /// Owes the release of every report identifier ahead of the waiting strokes, which ends a hold.
    #[must_use]
    pub const fn release_all(mut self) -> Self {
        self.owed = Owed::EVERY;
        self.owed_kept = Modifiers::NONE;
        self
    }

    /// Forgets every waiting stroke, every owed release, and a hold, as a lost link does.
    #[must_use]
    pub const fn reset(mut self) -> Self {
        self.runs = [None; Self::SLOTS];
        self.owed = Owed::NONE;
        self.owed_kept = Modifiers::NONE;
        self.down = Modifiers::NONE;
        self
    }

    /// The keyboard report that holds these modifiers down and no key.
    const fn alone(modifiers: Modifiers) -> Report {
        Report::Keyboard(KeyboardReport::modifiers_alone(modifiers))
    }

    /// The place of the run that the next stroke can join.
    fn last_place(&self) -> Option<usize> {
        self.runs.iter().flatten().count().checked_sub(1)
    }

    /// The run that the next stroke can join.
    fn last_waiting(&mut self) -> Option<&mut Run> {
        self.last_place()
            .and_then(|index| self.runs.get_mut(index))
            .and_then(Option::as_mut)
    }

    /// The modifiers of the hold that a further stroke can join, or none without such a hold.
    #[must_use]
    pub fn held(&self) -> Modifiers {
        let last = self
            .last_place()
            .and_then(|index| self.runs.get(index))
            .copied()
            .flatten();
        match last {
            Some(run) if run.ends => Modifiers::NONE,
            Some(run) => run.kept,
            None if self.owed.holds(ReportId::Keyboard) => self.owed_kept,
            None => self.down,
        }
    }

    /// Adds one stroke to the last waiting run or to a free slot, and reports whether it found room.
    fn queue(mut self, press: Report, kept: Modifiers) -> (Self, bool) {
        let longest_run = self.longest_run;
        let waiting = self.runs.iter().flatten().count();
        let joined = self
            .last_waiting()
            .filter(|run| run.press == press && run.kept == kept && !run.ends);
        let queued = match joined {
            Some(run) if run.strokes < longest_run => {
                run.strokes += 1;
                true
            }
            Some(_) => false,
            None => match self.runs.get_mut(waiting) {
                Some(slot) if longest_run > 0 => {
                    *slot = Some(Run {
                        press,
                        strokes: 1,
                        kept,
                        ends: false,
                    });
                    true
                }
                Some(_) | None => false,
            },
        };
        if !queued {
            self.dropped = self.dropped.saturating_add(1);
        }
        (self, queued)
    }
}

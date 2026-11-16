//! The tools that work without a host: a countdown, a stopwatch, a focus cycle, and a wall clock.
//!
//! Each tool measures the time between the instants that it takes.
//! A backward instant adds no time, because the tool keeps the later instant as its start.

use crate::time::Micros;

const SECOND_US: u64 = 1_000_000;
const MINUTE_US: u64 = 60 * SECOND_US;
const DAY_SECONDS: i64 = 24 * 60 * 60;

/// The time from `since` to `at`, and the instant that the next measure starts from.
///
/// A backward instant passes no time and keeps `since`, so a fault of the clock adds nothing later.
const fn passed(since: Micros, at: Micros) -> (u64, Micros) {
    if at.0 < since.0 {
        (0, since)
    } else {
        (at.0 - since.0, at)
    }
}

/// A countdown that runs down from a set time and alerts once at zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Countdown {
    set_us: u64,
    left_us: u64,
    /// The instant of the last update while the countdown runs.
    since: Option<Micros>,
}

impl Countdown {
    #[must_use]
    pub const fn new(set_us: u64) -> Self {
        Self {
            set_us,
            left_us: set_us,
            since: None,
        }
    }

    #[must_use]
    pub const fn set_us(&self) -> u64 {
        self.set_us
    }

    #[must_use]
    pub const fn left_us(&self) -> u64 {
        self.left_us
    }

    #[must_use]
    pub const fn running(&self) -> bool {
        self.since.is_some()
    }

    /// Starts or resumes the countdown, and a finished one starts again from its set time.
    pub const fn start(&mut self, at: Micros) {
        if self.left_us == 0 {
            self.left_us = self.set_us;
        }
        if self.left_us > 0 && self.since.is_none() {
            self.since = Some(at);
        }
    }

    /// Pauses the countdown with the time that passed up to the instant.
    pub const fn pause(&mut self, at: Micros) {
        self.advance(at);
        self.since = None;
    }

    /// Sets another time, which stops the countdown.
    pub const fn set(&mut self, set_us: u64) {
        self.set_us = set_us;
        self.left_us = set_us;
        self.since = None;
    }

    /// Moves the countdown to an instant and reports whether it reached zero at this update.
    pub const fn advance(&mut self, at: Micros) -> bool {
        let Some(since) = self.since else {
            return false;
        };
        let (elapsed, next) = passed(since, at);
        self.left_us = self.left_us.saturating_sub(elapsed);
        if self.left_us == 0 {
            self.since = None;
            return true;
        }
        self.since = Some(next);
        false
    }
}

/// A stopwatch that counts up while it runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stopwatch {
    elapsed_us: u64,
    since: Option<Micros>,
}

impl Stopwatch {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            elapsed_us: 0,
            since: None,
        }
    }

    #[must_use]
    pub const fn elapsed_us(&self) -> u64 {
        self.elapsed_us
    }

    #[must_use]
    pub const fn running(&self) -> bool {
        self.since.is_some()
    }

    pub const fn start(&mut self, at: Micros) {
        if self.since.is_none() {
            self.since = Some(at);
        }
    }

    pub const fn pause(&mut self, at: Micros) {
        self.advance(at);
        self.since = None;
    }

    pub const fn reset(&mut self) {
        *self = Self::new();
    }

    /// Moves the stopwatch to an instant.
    pub const fn advance(&mut self, at: Micros) {
        if let Some(since) = self.since {
            let (elapsed, next) = passed(since, at);
            self.elapsed_us = self.elapsed_us.saturating_add(elapsed);
            self.since = Some(next);
        }
    }
}

/// A phase of the focus cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Work,
    Rest,
    LongRest,
}

impl Phase {
    /// The length of the phase.
    #[must_use]
    pub const fn length_us(self) -> u64 {
        match self {
            Self::Work => 25 * MINUTE_US,
            Self::Rest => 5 * MINUTE_US,
            Self::LongRest => 15 * MINUTE_US,
        }
    }
}

/// A focus cycle of work and rest, which waits for a start at the beginning of each phase.
///
/// Every fourth work ends in a long rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Focus {
    phase: Phase,
    /// The works that ended since the cycle began.
    works: u8,
    countdown: Countdown,
}

impl Focus {
    /// The works between two long rests.
    pub const LONG_REST_EVERY: u8 = 4;

    #[must_use]
    pub const fn new() -> Self {
        Self {
            phase: Phase::Work,
            works: 0,
            countdown: Countdown::new(Phase::Work.length_us()),
        }
    }

    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    #[must_use]
    pub const fn works(&self) -> u8 {
        self.works
    }

    #[must_use]
    pub const fn left_us(&self) -> u64 {
        self.countdown.left_us()
    }

    #[must_use]
    pub const fn running(&self) -> bool {
        self.countdown.running()
    }

    pub const fn start(&mut self, at: Micros) {
        self.countdown.start(at);
    }

    pub const fn pause(&mut self, at: Micros) {
        self.countdown.pause(at);
    }

    /// Ends the phase now, as if its time ran out.
    pub const fn skip(&mut self) {
        self.next();
    }

    /// Moves the cycle to an instant and reports whether a phase ended at this update.
    pub const fn advance(&mut self, at: Micros) -> bool {
        if self.countdown.advance(at) {
            self.next();
            return true;
        }
        false
    }

    const fn next(&mut self) {
        self.phase = match self.phase {
            Phase::Work => {
                self.works = self.works.saturating_add(1);
                if self.works.is_multiple_of(Self::LONG_REST_EVERY) {
                    Phase::LongRest
                } else {
                    Phase::Rest
                }
            }
            Phase::Rest | Phase::LongRest => Phase::Work,
        };
        self.countdown.set(self.phase.length_us());
    }
}

impl Default for Focus {
    fn default() -> Self {
        Self::new()
    }
}

/// A time of day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeOfDay {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// The wall time that a host set, carried forward by the instants of the device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WallClock {
    /// The seconds since the Unix epoch, the local offset in minutes, and the instant of the setting.
    set: Option<(u64, i16, Micros)>,
}

impl WallClock {
    #[must_use]
    pub const fn new() -> Self {
        Self { set: None }
    }

    /// Takes the seconds since the Unix epoch and the local offset in minutes at an instant.
    pub const fn set(&mut self, seconds: u64, offset_minutes: i16, at: Micros) {
        self.set = Some((seconds, offset_minutes, at));
    }

    /// The local time of day at an instant, or none before a host gave the time.
    ///
    /// An instant before the setting gives the set time, so the clock never shows an earlier time.
    #[must_use]
    pub fn local(&self, at: Micros) -> Option<TimeOfDay> {
        let (seconds, offset_minutes, since) = self.set?;
        let (elapsed, _) = passed(since, at);
        let utc = i64::try_from(seconds.saturating_add(elapsed / SECOND_US)).ok()?;
        let local = utc + i64::from(offset_minutes) * 60;
        let of_day = local.rem_euclid(DAY_SECONDS);
        Some(TimeOfDay {
            hour: u8::try_from(of_day / 3600).ok()?,
            minute: u8::try_from(of_day / 60 % 60).ok()?,
            second: u8::try_from(of_day % 60).ok()?,
        })
    }
}

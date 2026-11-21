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
    match at.0.checked_sub(since.0) {
        Some(passed) => (passed, at),
        None => (0, since),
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

/// A wall time with the instant of its setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WallTime {
    /// The seconds since the Unix epoch in universal time.
    pub seconds: u64,
    /// The local offset in minutes.
    pub offset_minutes: i16,
    pub at: Micros,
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

    /// The local offset in minutes of the last setting, or none before a setting.
    #[must_use]
    pub const fn offset(&self) -> Option<i16> {
        match self.set {
            Some((_, offset_minutes, _)) => Some(offset_minutes),
            None => None,
        }
    }

    /// The local time of day at an instant, or none before a host gave the time.
    ///
    /// An instant before the setting gives the set time, so the clock never shows an earlier time.
    #[must_use]
    pub fn local(&self, at: Micros) -> Option<TimeOfDay> {
        let of_day = self.local_seconds(at)?.rem_euclid(DAY_SECONDS);
        Some(TimeOfDay {
            hour: u8::try_from(of_day / 3600).ok()?,
            minute: u8::try_from(of_day / 60 % 60).ok()?,
            second: u8::try_from(of_day % 60).ok()?,
        })
    }

    /// The whole seconds of local time since the Unix epoch at an instant, or none before a host gave the time.
    ///
    /// An instant before the setting gives the set time, as for [`Self::local`].
    #[must_use]
    pub fn local_seconds(&self, at: Micros) -> Option<i64> {
        let (seconds, offset_minutes, since) = self.set?;
        let (elapsed, _) = passed(since, at);
        let utc = i64::try_from(seconds.saturating_add(elapsed / SECOND_US)).ok()?;
        Some(utc + i64::from(offset_minutes) * 60)
    }
}

/// A minute of the local day, from 00:00 through 23:59.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MinuteOfDay(u16);

impl MinuteOfDay {
    /// The minutes of one day.
    pub const DAY: u16 = 24 * 60;

    #[must_use]
    pub const fn new(minute: u16) -> Option<Self> {
        if minute < Self::DAY {
            Some(Self(minute))
        } else {
            None
        }
    }

    /// The minute of an hour from 0 through 23 and a minute of the hour from 0 through 59.
    #[must_use]
    pub fn at(hour: u8, minute: u8) -> Option<Self> {
        if hour < 24 && minute < 60 {
            Some(Self(u16::from(hour) * 60 + u16::from(minute)))
        } else {
            None
        }
    }

    /// The minutes since midnight.
    #[must_use]
    pub const fn value(self) -> u16 {
        self.0
    }

    /// The hour from 0 through 23.
    #[must_use]
    pub fn hour(self) -> u8 {
        u8::try_from(self.0 / 60).unwrap_or(u8::MAX)
    }

    /// The minute of the hour from 0 through 59.
    #[must_use]
    pub fn minute(self) -> u8 {
        u8::try_from(self.0 % 60).unwrap_or(u8::MAX)
    }

    /// The minute that lies `minutes` later, or earlier for a negative count, past midnight in both directions.
    #[must_use]
    pub fn moved(self, minutes: i16) -> Self {
        let day = i32::from(Self::DAY);
        let moved = (i32::from(self.0) + i32::from(minutes)).rem_euclid(day);
        u16::try_from(moved).map_or(self, Self)
    }
}

/// The set time of the alarm tool and whether it fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alarm {
    pub at: MinuteOfDay,
    pub armed: bool,
}

impl Alarm {
    /// A disarmed tool set to 07:00.
    pub const DEFAULT: Self = Self {
        at: MinuteOfDay(7 * 60),
        armed: false,
    };
    /// The minutes of a knob step, and of a step while a contact holds the panel.
    pub const STEP_MINUTES: (i16, i16) = (5, 60);

    /// The set time after a knob step, or none for an armed tool, which refuses steps.
    #[must_use]
    pub fn stepped(self, clockwise: bool, held: bool) -> Option<Self> {
        if self.armed {
            return None;
        }
        let (step, hour) = Self::STEP_MINUTES;
        let minutes = if held { hour } else { step };
        Some(Self {
            at: self.at.moved(if clockwise { minutes } else { -minutes }),
            ..self
        })
    }
}

/// One tool of the tool list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Clock,
    Countdown,
    Stopwatch,
    Focus,
    Alarm,
}

impl Tool {
    /// Every tool.
    pub const ALL: [Self; 5] = [
        Self::Clock,
        Self::Countdown,
        Self::Stopwatch,
        Self::Focus,
        Self::Alarm,
    ];
    /// The tools that run and pause, in the order of the timers list.
    pub const TIMERS: [Self; 3] = [Self::Countdown, Self::Stopwatch, Self::Focus];
}

/// What the view of a tool shows, in whole seconds.
///
/// `done` holds while the end of the countdown or the phase shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readout {
    /// The local time of day, or none before a host gave the time.
    Clock(Option<TimeOfDay>),
    Countdown {
        left_s: u32,
        set_s: u32,
        running: bool,
        done: bool,
    },
    Stopwatch {
        elapsed_s: u32,
        running: bool,
    },
    /// The phase that runs or waits for a start, with the works that ended since the cycle began.
    Focus {
        phase: Phase,
        left_s: u32,
        works: u8,
        running: bool,
        done: bool,
    },
    /// The set time and the armed flag that the settings keep, whether a host gave the wall time, and whether the firing shows.
    Alarm {
        at: MinuteOfDay,
        armed: bool,
        clock_set: bool,
        done: bool,
    },
}

impl Readout {
    /// The tool that shows the readout.
    #[must_use]
    pub const fn tool(self) -> Tool {
        match self {
            Self::Clock(_) => Tool::Clock,
            Self::Countdown { .. } => Tool::Countdown,
            Self::Stopwatch { .. } => Tool::Stopwatch,
            Self::Focus { .. } => Tool::Focus,
            Self::Alarm { .. } => Tool::Alarm,
        }
    }
}

/// The tools of the device, with the end of a countdown, a phase, or the alarm that shows until the next input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tools {
    clock: WallClock,
    countdown: Countdown,
    stopwatch: Stopwatch,
    focus: Focus,
    /// The tool whose end shows until the next input.
    ended: Option<Tool>,
    /// The instant of the last advance, which the clock shows.
    now: Micros,
    /// The local second that the wall clock read at the last advance, or none before a wall time in this run.
    read: Option<i64>,
    /// The local second of the start of the minute that the alarm fired at last.
    fired: Option<i64>,
}

/// The whole seconds of a time, rounded up, so a countdown shows zero only at its end.
fn whole_seconds_up(us: u64) -> u32 {
    u32::try_from(us.div_ceil(SECOND_US)).unwrap_or(u32::MAX)
}

impl Tools {
    /// The time of a new countdown.
    pub const COUNTDOWN_US: u64 = 5 * MINUTE_US;
    /// The shortest and the longest time that a step sets on a countdown.
    pub const COUNTDOWN_LIMITS_US: (u64, u64) = (MINUTE_US, 99 * MINUTE_US);

    #[must_use]
    pub const fn new() -> Self {
        Self {
            clock: WallClock::new(),
            countdown: Countdown::new(Self::COUNTDOWN_US),
            stopwatch: Stopwatch::new(),
            focus: Focus::new(),
            ended: None,
            now: Micros(0),
            read: None,
            fired: None,
        }
    }

    /// Moves every tool to an instant and reports whether a countdown, a phase, or the alarm ended.
    pub fn advance(&mut self, at: Micros, alarm: Alarm) -> bool {
        self.now = Micros(self.now.0.max(at.0));
        self.stopwatch.advance(at);
        let counted = self.countdown.advance(at);
        let phased = self.focus.advance(at);
        let fired = self.fire(alarm);
        if counted {
            self.ended = Some(Tool::Countdown);
        }
        if phased {
            self.ended = Some(Tool::Focus);
        }
        if fired {
            self.ended = Some(Tool::Alarm);
        }
        counted || phased || fired
    }

    /// Reads the wall clock at the last instant and reports whether the alarm fires.
    ///
    /// An armed alarm fires on a reading inside its minute whose previous reading lies before the minute, once for each occurrence of the minute.
    /// A host time that corrects the clock into the minute fires, and one that corrects it back after a firing fires nothing more.
    fn fire(&mut self, alarm: Alarm) -> bool {
        let read = self.clock.local_seconds(self.now);
        let previous = core::mem::replace(&mut self.read, read);
        let (Some(previous), Some(read), true) = (previous, read, alarm.armed) else {
            return false;
        };
        let day = read.div_euclid(DAY_SECONDS);
        let start = day * DAY_SECONDS + i64::from(alarm.at.value()) * 60;
        let fires =
            previous < start && (start..start + 60).contains(&read) && self.fired != Some(start);
        if fires {
            self.fired = Some(start);
        }
        fires
    }

    /// Ends the showing of an end, as any input does.
    pub const fn acknowledge(&mut self) {
        self.ended = None;
    }

    /// The tool whose end shows until the next input.
    #[must_use]
    pub const fn ended(&self) -> Option<Tool> {
        self.ended
    }

    /// Takes the wall time that a host gives at an instant.
    pub const fn set_time(&mut self, seconds: u64, offset_minutes: i16, at: Micros) {
        self.clock.set(seconds, offset_minutes, at);
    }

    /// Takes the universal time that a network gives at an instant and returns the wall time that the clock took.
    ///
    /// A network gives no local offset, so the clock keeps the offset of its last setting and takes universal time before any setting.
    pub const fn set_universal_time(&mut self, seconds: u64, at: Micros) -> WallTime {
        let offset_minutes = match self.clock.offset() {
            Some(offset_minutes) => offset_minutes,
            None => 0,
        };
        self.clock.set(seconds, offset_minutes, at);
        WallTime {
            seconds,
            offset_minutes,
            at,
        }
    }

    /// Starts or pauses a tool, as the boot key does on its view.
    ///
    /// The clock takes no start, and the settings keep the armed flag of the alarm.
    pub const fn toggle(&mut self, tool: Tool, at: Micros) {
        match tool {
            Tool::Clock | Tool::Alarm => {}
            Tool::Countdown => {
                if self.countdown.running() {
                    self.countdown.pause(at);
                } else {
                    self.countdown.start(at);
                }
            }
            Tool::Stopwatch => {
                if self.stopwatch.running() {
                    self.stopwatch.pause(at);
                } else {
                    self.stopwatch.start(at);
                }
            }
            Tool::Focus => {
                if self.focus.running() {
                    self.focus.pause(at);
                } else {
                    self.focus.start(at);
                }
            }
        }
    }

    /// Takes a knob step on the view of a paused tool and reports whether the tool changed.
    ///
    /// A step sets a countdown by one minute, resets a stopwatch, and skips a phase of the focus cycle.
    ///
    /// The settings keep the set time of the alarm, so a step changes no tool of the alarm here.
    pub const fn step(&mut self, tool: Tool, clockwise: bool) -> bool {
        match tool {
            Tool::Clock | Tool::Alarm => false,
            Tool::Countdown => {
                if self.countdown.running() {
                    return false;
                }
                let (shortest, longest) = Self::COUNTDOWN_LIMITS_US;
                let set = self.countdown.set_us();
                let next = if clockwise {
                    set.saturating_add(MINUTE_US)
                } else {
                    set.saturating_sub(MINUTE_US)
                };
                let next = if next < shortest {
                    shortest
                } else if next > longest {
                    longest
                } else {
                    next
                };
                self.countdown.set(next);
                next != set
            }
            Tool::Stopwatch => {
                if self.stopwatch.running() {
                    return false;
                }
                self.stopwatch.reset();
                true
            }
            Tool::Focus => {
                if self.focus.running() {
                    return false;
                }
                self.focus.skip();
                true
            }
        }
    }

    /// What the view of a tool shows at the last instant, with the alarm that the settings keep.
    #[must_use]
    pub fn readout(&self, tool: Tool, alarm: Alarm) -> Readout {
        match tool {
            Tool::Clock => Readout::Clock(self.clock.local(self.now)),
            Tool::Countdown => Readout::Countdown {
                left_s: whole_seconds_up(self.countdown.left_us()),
                set_s: whole_seconds_up(self.countdown.set_us()),
                running: self.countdown.running(),
                done: matches!(self.ended, Some(Tool::Countdown)),
            },
            Tool::Stopwatch => Readout::Stopwatch {
                elapsed_s: u32::try_from(self.stopwatch.elapsed_us() / SECOND_US)
                    .unwrap_or(u32::MAX),
                running: self.stopwatch.running(),
            },
            Tool::Focus => Readout::Focus {
                phase: self.focus.phase(),
                left_s: whole_seconds_up(self.focus.left_us()),
                works: self.focus.works(),
                running: self.focus.running(),
                done: matches!(self.ended, Some(Tool::Focus)),
            },
            Tool::Alarm => Readout::Alarm {
                at: alarm.at,
                armed: alarm.armed,
                clock_set: self.clock.local_seconds(self.now).is_some(),
                done: matches!(self.ended, Some(Tool::Alarm)),
            },
        }
    }
}

impl Default for Tools {
    fn default() -> Self {
        Self::new()
    }
}

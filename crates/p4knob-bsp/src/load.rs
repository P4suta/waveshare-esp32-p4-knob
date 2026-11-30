//! The share of time that a core spends in its idle task, from the run time statistics of the kernel.

/// One reading of the clock of the run time statistics and of the idle counter of one core, both in microseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdleReading {
    pub at_us: u64,
    pub idle_us: u64,
}

/// The thousandths of the interval between two readings that the idle task ran, rounded down.
///
/// The kernel adds a run of the idle task to its counter when the core switches away from it, so a run that spans a reading moves into the next interval.
/// A counter that ran past its interval reads as a thousand.
/// An empty interval, a clock that ran backward, and an idle counter that ran backward give no share.
#[must_use]
pub fn idle_permille(earlier: IdleReading, later: IdleReading) -> Option<u16> {
    let elapsed = later
        .at_us
        .checked_sub(earlier.at_us)
        .filter(|us| *us > 0)?;
    let idle = later.idle_us.checked_sub(earlier.idle_us)?.min(elapsed);
    let permille = u128::from(idle) * 1_000 / u128::from(elapsed);
    u16::try_from(permille).ok()
}

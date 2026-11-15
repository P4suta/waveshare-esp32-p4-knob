use crate::ports::Timebase;
use device_core::time::Micros;

/// How long a task waits before it starts a peripheral again that took no start.
pub const RESTART_PAUSE_US: u64 = 1_000_000;

/// Waits for a duration on the clock of the board.
pub async fn pause(time: &impl Timebase, duration_us: u64) {
    time.wait_until(Micros(time.now().0.saturating_add(duration_us)))
        .await;
}

/// Waits for a number of milliseconds, as the chip crates state their waits.
pub async fn pause_ms(time: &impl Timebase, duration_ms: u16) {
    pause(time, u64::from(duration_ms) * 1_000).await;
}

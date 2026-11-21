use core::{
    cell::Cell,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};
use critical_section::Mutex;
use device_core::time::Micros;
use device_runtime::ports::Timebase;
use embassy_time::{Instant, Timer};
use p4knob_bsp::sampling::Forward;

/// The clock rule of the board, which every reading of the timer passes.
static CLOCK: Mutex<Cell<Forward>> = Mutex::new(Cell::new(Forward::new()));
/// The waits that the tasks began, which grow while the thread polls them.
static WAITS: AtomicU32 = AtomicU32::new(0);

/// How many waits the tasks began since the start.
#[must_use]
pub fn waits() -> u32 {
    WAITS.load(Ordering::Relaxed)
}

/// The time since the device started, which never moves backward.
///
/// The timer of the chip can step back while the motor spins, and the clock rule of the board keeps every instant from falling.
/// The timer guard repairs such a step within 500 µs, and the rule takes back the lead of a repaired step.
///
/// The reading happens inside the section, so the readings of the tasks and of the sampler enter the rule in the order of their reads.
#[must_use]
#[expect(
    clippy::disallowed_methods,
    reason = "the clock rule reads the timer here alone"
)]
pub fn now() -> Micros {
    critical_section::with(|section| {
        let reading = Micros(Instant::now().as_micros());
        let cell = CLOCK.borrow(section);
        let mut clock = cell.get();
        let at = clock.at(reading);
        cell.set(clock);
        at
    })
}

/// The time from an earlier instant of the clock until now, which a repaired step of the timer shortens by no more than the gap between two readings.
#[must_use]
pub fn since(earlier: Micros) -> Duration {
    Duration::from_micros(now().forward_since(earlier))
}

/// The reading of the timer at which a wait for an instant arms next, or none once the clock reached the instant.
///
/// The reading happens inside the section, as in [`now`].
#[expect(
    clippy::disallowed_methods,
    reason = "the clock rule reads the timer here alone"
)]
fn arm(at: Micros) -> Option<Instant> {
    critical_section::with(|section| {
        let reading = Micros(Instant::now().as_micros());
        let cell = CLOCK.borrow(section);
        let mut clock = cell.get();
        let next = clock.arm(reading, at);
        cell.set(clock);
        next.map(|reading| Instant::from_micros(reading.0))
    })
}

/// The clock of the device, which the framework's timer drives.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemTime;

impl Timebase for SystemTime {
    fn now(&self) -> Micros {
        now()
    }

    /// Waits until the clock reaches an instant.
    ///
    /// A wait that armed inside a step of the timer ends at the repair of the step, so the wait arms again after each wake.
    fn wait_until(&self, at: Micros) -> impl Future<Output = ()> {
        WAITS.fetch_add(1, Ordering::Relaxed);
        async move {
            while let Some(reading) = arm(at) {
                Timer::at(reading).await;
            }
        }
    }
}

use core::{
    cell::Cell,
    sync::atomic::{AtomicU32, Ordering},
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
/// No guard restores that timer yet, so a wait that such a step interrupts lasts longer by the step.
#[must_use]
pub fn now() -> Micros {
    let reading = Micros(Instant::now().as_micros());
    critical_section::with(|section| {
        let cell = CLOCK.borrow(section);
        let mut clock = cell.get();
        let at = clock.at(reading);
        cell.set(clock);
        at
    })
}

/// The reading of the timer at which the clock reaches an instant.
fn timer(at: Micros) -> Instant {
    let reading = critical_section::with(|section| CLOCK.borrow(section).get().timer(at));
    Instant::from_micros(reading.0)
}

/// The clock of the device, which the framework's timer drives.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemTime;

impl Timebase for SystemTime {
    fn now(&self) -> Micros {
        now()
    }

    fn wait_until(&self, at: Micros) -> impl Future<Output = ()> {
        WAITS.fetch_add(1, Ordering::Relaxed);
        Timer::at(timer(at))
    }
}

use core::cell::Cell;
use critical_section::Mutex;
use device_core::time::Micros;
use device_runtime::ports::Timebase;
use embassy_time::{Instant, Timer};
use p4knob_bsp::sampling::Forward;

/// The furthest instant that the clock gave.
static CLOCK: Mutex<Cell<Forward>> = Mutex::new(Cell::new(Forward::new()));

/// The time since the device started, which never moves backward.
///
/// The timer of the chip can step back while the motor spins, and the clock then repeats the furthest instant that it gave.
/// No guard restores that timer yet, so a wait lasts longer by such a step.
#[must_use]
pub fn now() -> Micros {
    let raw = Micros(Instant::now().as_micros());
    critical_section::with(|section| {
        let cell = CLOCK.borrow(section);
        let mut clock = cell.get();
        let at = clock.at(raw);
        cell.set(clock);
        at
    })
}

/// The clock of the device, which the framework's timer drives.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemTime;

impl Timebase for SystemTime {
    fn now(&self) -> Micros {
        now()
    }

    fn wait_until(&self, at: Micros) -> impl Future<Output = ()> {
        Timer::at(Instant::from_micros(at.0))
    }
}

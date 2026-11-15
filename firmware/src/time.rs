use device_core::time::Micros;
use device_runtime::ports::Timebase;
use embassy_time::{Instant, Timer};

/// The clock of the device, which the framework's timer drives.
///
/// No guard keeps the timer from stepping back yet, and the motor adapter has to add one.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemTime;

impl Timebase for SystemTime {
    fn now(&self) -> Micros {
        Micros(Instant::now().as_micros())
    }

    fn wait_until(&self, at: Micros) -> impl Future<Output = ()> {
        Timer::at(Instant::from_micros(at.0))
    }
}

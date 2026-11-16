use crate::ffi::guard::Guard;
use device_runtime::ports::{Drive, MotorIo};
use esp_idf_svc::hal::gpio::{Output, PinDriver};
use p4knob_bsp::{
    haptics::{BRAKE, COAST, SPIN},
    pins::Level,
};

/// The vibration motor behind both inputs of its driver.
///
/// The motor spins only while the guard of the system timer runs, so a missing guard leaves it silent.
pub struct Motor {
    inputs: [PinDriver<'static, Output>; 2],
    guard: Option<Guard>,
}

impl Motor {
    /// Takes both inputs of the motor driver, which the output helper built at coast, and the guard if it started.
    #[must_use]
    pub const fn new(inputs: [PinDriver<'static, Output>; 2], guard: Option<Guard>) -> Self {
        Self { inputs, guard }
    }

    /// Drives both inputs, the second one first, so a change from brake to coast passes no reverse drive.
    fn set(&mut self, levels: [Level; 2]) {
        for (input, level) in self.inputs.iter_mut().zip(levels).rev() {
            if let Err(error) = input.set_level(level.is_high().into()) {
                log::warn!("motor input took no level: {error}");
            }
        }
    }
}

impl MotorIo for Motor {
    fn drive(&mut self, drive: Drive) {
        let levels = match drive {
            Drive::Spin if self.guard.as_ref().is_some_and(Guard::hold) => SPIN,
            Drive::Spin | Drive::Coast => COAST,
            Drive::Brake => BRAKE,
        };
        self.set(levels);
        if drive == Drive::Coast
            && let Some(guard) = &self.guard
        {
            guard.release();
        }
    }
}

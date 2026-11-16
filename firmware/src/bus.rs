use device_runtime::ports::{
    ClockFault, ClockIo, ControllerFault, ControllerIo, MotionFault, MotionIo, PowerFault, PowerIo,
};
use esp_idf_svc::hal::{
    delay::TickType,
    gpio::{Output, PinDriver},
    i2c::I2cDriver,
};
use p4knob_bsp::{
    bus::{CAPACITIVE_CONTROLLER, CLOCK, MOTION_SENSOR, POWER},
    pins::CONTROLLER_IN_RESET,
};

/// The longest wait of one bus transfer, so a stuck bus faults instead of holding the thread.
const TRANSFER_TIMEOUT_MS: u64 = 20;

/// The shared bus with the reset line of the capacitive controller, which one task owns.
pub struct Bus {
    bus: I2cDriver<'static>,
    reset: PinDriver<'static, Output>,
}

impl Bus {
    /// Takes the shared bus and the reset line of the capacitive controller, which the output helper built in reset.
    #[must_use]
    pub const fn new(bus: I2cDriver<'static>, reset: PinDriver<'static, Output>) -> Self {
        Self { bus, reset }
    }
}

impl ControllerIo for Bus {
    fn reset(&mut self, asserted: bool) -> Result<(), ControllerFault> {
        self.reset
            .set_level(CONTROLLER_IN_RESET.when(asserted).is_high().into())
            .map_err(|_| ControllerFault)
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), ControllerFault> {
        self.bus
            .write(
                CAPACITIVE_CONTROLLER.address.value(),
                bytes,
                TickType::new_millis(TRANSFER_TIMEOUT_MS).0,
            )
            .map_err(|_| ControllerFault)
    }

    fn read(&mut self, bytes: &mut [u8]) -> Result<(), ControllerFault> {
        self.bus
            .read(
                CAPACITIVE_CONTROLLER.address.value(),
                bytes,
                TickType::new_millis(TRANSFER_TIMEOUT_MS).0,
            )
            .map_err(|_| ControllerFault)
    }
}

impl ClockIo for Bus {
    fn write(&mut self, bytes: &[u8]) -> Result<(), ClockFault> {
        self.bus
            .write(
                CLOCK.address.value(),
                bytes,
                TickType::new_millis(TRANSFER_TIMEOUT_MS).0,
            )
            .map_err(|_| ClockFault)
    }

    fn read(&mut self, bytes: &mut [u8]) -> Result<(), ClockFault> {
        self.bus
            .read(
                CLOCK.address.value(),
                bytes,
                TickType::new_millis(TRANSFER_TIMEOUT_MS).0,
            )
            .map_err(|_| ClockFault)
    }
}

impl PowerIo for Bus {
    fn read(&mut self, register: u8) -> Result<u8, PowerFault> {
        let mut value = [0];
        self.bus
            .write_read(
                POWER.address.value(),
                &[register],
                &mut value,
                TickType::new_millis(TRANSFER_TIMEOUT_MS).0,
            )
            .map_err(|_| PowerFault)?;
        let [read] = value;
        Ok(read)
    }
}

impl MotionIo for Bus {
    fn write(&mut self, bytes: [u8; 2]) -> Result<(), MotionFault> {
        self.bus
            .write(
                MOTION_SENSOR.address.value(),
                &bytes,
                TickType::new_millis(TRANSFER_TIMEOUT_MS).0,
            )
            .map_err(|_| MotionFault)
    }

    fn read(&mut self, register: u8, bytes: &mut [u8]) -> Result<(), MotionFault> {
        self.bus
            .write_read(
                MOTION_SENSOR.address.value(),
                &[register],
                bytes,
                TickType::new_millis(TRANSFER_TIMEOUT_MS).0,
            )
            .map_err(|_| MotionFault)
    }
}

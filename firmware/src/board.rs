use crate::{
    absent::{NoController, NoMotor, NoPanel, NoStore},
    ffi::usb::UsbDevice,
    link::UsbLink,
    sampler::{Keys, Knob, Sampler, Switches},
    time::SystemTime,
};
use device_runtime::board::{Board, Ports};
use esp_idf_svc::{
    hal::{
        gpio::{Output, OutputPin, PinDriver, Pull},
        peripherals::Peripherals,
    },
    sys::EspError,
};
use p4knob_bsp::{
    pins::{
        AMPLIFIER_ENABLE, AMPLIFIER_ENABLED, BOOT_KEY, KNOB_CLOCKWISE, KNOB_COUNTERCLOCKWISE,
        Level, MOTOR_INPUTS, POWER_KEY, RADIO_ENABLE, RADIO_ENABLED,
    },
    wire,
};

/// The port types of the board.
#[derive(Debug, Clone, Copy)]
pub struct Onboard;

impl Ports for Onboard {
    type Time = SystemTime;
    type Knob = Knob;
    type Keys = Keys;
    type Controller = NoController;
    type Panel = NoPanel;
    type Motor = NoMotor;
    type Store = NoStore;
    type Hid = UsbLink;
}

/// The lines that stay at their inactive level until their adapters exist.
///
/// The amplifier and the coprocessor stay off, and the lines return to their reset state when this value drops.
pub struct Resting {
    _lines: [PinDriver<'static, Output>; 2],
}

/// Drives one enable line to its inactive level.
fn resting(
    pin: impl OutputPin + 'static,
    enabled: Level,
) -> Result<PinDriver<'static, Output>, EspError> {
    let mut line = PinDriver::output(pin)?;
    line.set_level(enabled.when(false).is_high().into())?;
    Ok(line)
}

/// The board with its ports, its running sampler, and the key levels at its start.
pub struct Started {
    pub board: Board<Onboard>,
    /// The enable lines that the program keeps inactive.
    pub resting: Resting,
    /// The sampler, which reads the switches until it drops.
    pub sampler: Sampler,
    /// Whether the pin of the boot key read high at the start.
    pub boot_key_high: bool,
    /// Whether the pin of the power key read high at the start.
    pub power_key_high: bool,
    /// Whether the USB port started, so that the host link can come up.
    pub usb_started: bool,
}

/// Binds the pins of the board to their wires and starts the sampler.
///
/// Both side keys take a pull-up, which fits both published levels of the power key.
///
/// # Errors
///
/// Returns the framework's error when a pin or the sampler fails to start.
pub fn start(peripherals: Peripherals) -> Result<Started, EspError> {
    let pins = peripherals.pins;
    let boot_key = PinDriver::input(wire!(pins.gpio35, BOOT_KEY), Pull::Up)?;
    let power_key = PinDriver::input(wire!(pins.gpio2, POWER_KEY), Pull::Up)?;
    let boot_key_high = boot_key.is_high();
    let power_key_high = power_key.is_high();
    let motor = NoMotor::new([
        PinDriver::output(wire!(pins.gpio22, MOTOR_INPUTS[0]))?,
        PinDriver::output(wire!(pins.gpio23, MOTOR_INPUTS[1]))?,
    ])?;
    let resting = Resting {
        _lines: [
            resting(wire!(pins.gpio53, AMPLIFIER_ENABLE), AMPLIFIER_ENABLED)?,
            resting(wire!(pins.gpio54, RADIO_ENABLE), RADIO_ENABLED)?,
        ],
    };
    let usb = UsbDevice::start()
        .inspect_err(|error| log::warn!("usb failed to start: {error}"))
        .ok();
    let usb_started = usb.is_some();
    let sampler = Sampler::start(Switches {
        clockwise: PinDriver::input(wire!(pins.gpio20, KNOB_CLOCKWISE), Pull::Up)?,
        counterclockwise: PinDriver::input(wire!(pins.gpio21, KNOB_COUNTERCLOCKWISE), Pull::Up)?,
        boot_key,
        power_key,
    })?;
    Ok(Started {
        board: Board {
            time: SystemTime,
            knob: Knob,
            keys: Keys,
            controller: NoController,
            panel: NoPanel,
            motor,
            store: NoStore,
            hid: UsbLink::new(usb),
        },
        resting,
        sampler,
        boot_key_high,
        power_key_high,
        usb_started,
    })
}

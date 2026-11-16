/// A pin of the chip by its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pin(u8);

impl Pin {
    #[must_use]
    pub const fn number(self) -> u8 {
        self.0
    }
}

/// The level of a pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Low,
    High,
}

impl Level {
    /// Reports whether a pin that reads high or low is at this level.
    #[must_use]
    pub const fn matches(self, high: bool) -> bool {
        matches!((self, high), (Self::High, true) | (Self::Low, false))
    }

    /// The level to drive a line whose active level is this one.
    #[must_use]
    pub const fn when(self, active: bool) -> Self {
        match (self, active) {
            (Self::Low, true) | (Self::High, false) => Self::Low,
            (Self::High, true) | (Self::Low, false) => Self::High,
        }
    }

    /// Reports whether this level is the high one.
    #[must_use]
    pub const fn is_high(self) -> bool {
        matches!(self, Self::High)
    }
}

/// The level of the boot key pin while a finger holds the key.
pub const BOOT_KEY_PRESSED: Level = Level::Low;
/// The level of the power key pin while a finger holds the key, which a device measurement has to confirm.
pub const POWER_KEY_PRESSED: Level = Level::High;
/// The level that a knob switch pin takes from its closed switch.
pub const KNOB_SWITCH_CLOSED: Level = Level::Low;
/// The level that holds the panel in reset.
pub const PANEL_IN_RESET: Level = Level::Low;
/// The level that holds the capacitive controller in reset.
pub const CONTROLLER_IN_RESET: Level = Level::Low;
/// The level of the interrupt line while the capacitive controller has a report.
pub const CONTROLLER_HAS_REPORT: Level = Level::Low;
/// The level that turns the amplifier on.
pub const AMPLIFIER_ENABLED: Level = Level::High;
/// The level that turns the coprocessor on.
pub const RADIO_ENABLED: Level = Level::High;

/// One wire of the board with the pin that carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wire {
    pub name: &'static str,
    pub pin: Pin,
}

impl Wire {
    #[must_use]
    pub const fn new(name: &'static str, pin: u8) -> Self {
        Self {
            name,
            pin: Pin(pin),
        }
    }
}

pub const POWER_KEY: Wire = Wire::new("power key", 2);
pub const CLOCK_INTERRUPT: Wire = Wire::new("clock interrupt", 3);
pub const MOTION_INTERRUPTS: [Wire; 2] = [
    Wire::new("motion interrupt 1", 4),
    Wire::new("motion interrupt 2", 5),
];
pub const RADIO_BOOT_STRAP: Wire = Wire::new("radio boot strap", 6);
pub const BUS_DATA: Wire = Wire::new("bus data", 7);
pub const BUS_CLOCK: Wire = Wire::new("bus clock", 8);
pub const AUDIO_DATA_OUT: Wire = Wire::new("audio data out", 9);
pub const AUDIO_WORD_SELECT: Wire = Wire::new("audio word select", 10);
pub const AUDIO_DATA_IN: Wire = Wire::new("audio data in", 11);
pub const AUDIO_BIT_CLOCK: Wire = Wire::new("audio bit clock", 12);
pub const AUDIO_MASTER_CLOCK: Wire = Wire::new("audio master clock", 13);
pub const RADIO_DATA: [Wire; 4] = [
    Wire::new("radio data 0", 14),
    Wire::new("radio data 1", 15),
    Wire::new("radio data 2", 16),
    Wire::new("radio data 3", 17),
];
pub const RADIO_CLOCK: Wire = Wire::new("radio clock", 18);
pub const RADIO_COMMAND: Wire = Wire::new("radio command", 19);
pub const KNOB_CLOCKWISE: Wire = Wire::new("knob clockwise", 20);
pub const KNOB_COUNTERCLOCKWISE: Wire = Wire::new("knob counterclockwise", 21);
pub const MOTOR_INPUTS: [Wire; 2] = [Wire::new("motor in 1", 22), Wire::new("motor in 2", 23)];
pub const CONTROLLER_INTERRUPT: Wire = Wire::new("controller interrupt", 26);
pub const CONTROLLER_RESET: Wire = Wire::new("controller reset", 27);
pub const PANEL_RESET: Wire = Wire::new("panel reset", 29);
pub const BOOT_KEY: Wire = Wire::new("boot key", 35);
pub const CONSOLE_TRANSMIT: Wire = Wire::new("console transmit", 37);
pub const CONSOLE_RECEIVE: Wire = Wire::new("console receive", 38);
pub const CARD_DATA: [Wire; 4] = [
    Wire::new("card data 0", 39),
    Wire::new("card data 1", 40),
    Wire::new("card data 2", 41),
    Wire::new("card data 3", 42),
];
pub const CARD_CLOCK: Wire = Wire::new("card clock", 43);
pub const CARD_COMMAND: Wire = Wire::new("card command", 44);
pub const AMPLIFIER_ENABLE: Wire = Wire::new("amplifier enable", 53);
pub const RADIO_ENABLE: Wire = Wire::new("radio enable", 54);

/// The first level of each output wire, which the firmware drives as it builds the pin.
///
/// Each line starts inactive or in reset, and its adapter changes it.
pub const FIRST_LEVELS: [(Wire, Level); 6] = [
    (MOTOR_INPUTS[0], Level::Low),
    (MOTOR_INPUTS[1], Level::Low),
    (CONTROLLER_RESET, CONTROLLER_IN_RESET),
    (PANEL_RESET, PANEL_IN_RESET),
    (AMPLIFIER_ENABLE, AMPLIFIER_ENABLED.when(false)),
    (RADIO_ENABLE, RADIO_ENABLED.when(false)),
];

/// The first level of an output wire, or `None` for a wire that the firmware doesn't drive.
#[must_use]
pub const fn first_level(wire: Wire) -> Option<Level> {
    let mut index = 0;
    while index < FIRST_LEVELS.len() {
        if FIRST_LEVELS[index].0.pin.number() == wire.pin.number() {
            return Some(FIRST_LEVELS[index].1);
        }
        index += 1;
    }
    None
}

/// Every wire that the board assigns, in the order of the pin numbers.
pub const RESERVED: [Wire; 36] = [
    POWER_KEY,
    CLOCK_INTERRUPT,
    MOTION_INTERRUPTS[0],
    MOTION_INTERRUPTS[1],
    RADIO_BOOT_STRAP,
    BUS_DATA,
    BUS_CLOCK,
    AUDIO_DATA_OUT,
    AUDIO_WORD_SELECT,
    AUDIO_DATA_IN,
    AUDIO_BIT_CLOCK,
    AUDIO_MASTER_CLOCK,
    RADIO_DATA[0],
    RADIO_DATA[1],
    RADIO_DATA[2],
    RADIO_DATA[3],
    RADIO_CLOCK,
    RADIO_COMMAND,
    KNOB_CLOCKWISE,
    KNOB_COUNTERCLOCKWISE,
    MOTOR_INPUTS[0],
    MOTOR_INPUTS[1],
    CONTROLLER_INTERRUPT,
    CONTROLLER_RESET,
    PANEL_RESET,
    BOOT_KEY,
    CONSOLE_TRANSMIT,
    CONSOLE_RECEIVE,
    CARD_DATA[0],
    CARD_DATA[1],
    CARD_DATA[2],
    CARD_DATA[3],
    CARD_CLOCK,
    CARD_COMMAND,
    AMPLIFIER_ENABLE,
    RADIO_ENABLE,
];

const _: () = assert!(
    shared(&RESERVED).is_none(),
    "two wires of the board share a pin"
);

/// Reads the pin number from the name that the framework crates give a pin field, such as `gpio7`.
#[must_use]
pub const fn field_number(field: &str) -> Option<u8> {
    const PREFIX: &[u8] = b"gpio";
    let bytes = field.as_bytes();
    if bytes.len() <= PREFIX.len() {
        return None;
    }
    let mut index = 0;
    while index < PREFIX.len() {
        if bytes[index] != PREFIX[index] {
            return None;
        }
        index += 1;
    }
    if bytes[index] == b'0' && bytes.len() > PREFIX.len() + 1 {
        return None;
    }
    let mut number: u16 = 0;
    while index < bytes.len() {
        if !bytes[index].is_ascii_digit() {
            return None;
        }
        number = number * 10 + (bytes[index] - b'0') as u16;
        if number > u8::MAX as u16 {
            return None;
        }
        index += 1;
    }
    Some(number as u8)
}

/// Takes a pin field out of a set of pins and stops the build unless the field is the pin of the wire.
///
/// The firmware names a pin once, by its field, and the wire states the role that the field has to carry.
#[macro_export]
macro_rules! wire {
    ($pins:ident . $field:ident, $wire:expr) => {{
        const _: () = assert!(
            matches!(
                $crate::pins::field_number(stringify!($field)),
                Some(number) if number == $wire.pin.number()
            ),
            concat!(
                stringify!($field),
                " isn't the pin of the wire that the code names"
            )
        );
        $pins.$field
    }};
}

/// Finds the first pin that two wires share.
#[must_use]
pub const fn shared(wires: &[Wire]) -> Option<Pin> {
    let mut first = 0;
    while first < wires.len() {
        let mut other = first + 1;
        while other < wires.len() {
            if wires[first].pin.0 == wires[other].pin.0 {
                return Some(wires[first].pin);
            }
            other += 1;
        }
        first += 1;
    }
    None
}

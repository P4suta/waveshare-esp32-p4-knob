//! The command sequences of a CO5300 panel that shows 16 bits per pixel in red, green, blue order.
//!
//! The sequences follow the publisher's driver, and the tests compare them with its recorded trace.
#![no_std]

/// The most parameter bytes that one command of these sequences carries.
pub const PARAMETER_CAPACITY: usize = 4;

/// One command to the panel with its parameter bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    opcode: u8,
    parameters: [u8; PARAMETER_CAPACITY],
    length: u8,
}

impl Command {
    const fn new<const N: usize>(opcode: u8, parameters: [u8; N]) -> Self {
        const { assert!(N <= PARAMETER_CAPACITY) };
        let mut stored = [0; PARAMETER_CAPACITY];
        let mut index = 0;
        while index < N {
            stored[index] = parameters[index];
            index += 1;
        }
        Self {
            opcode,
            parameters: stored,
            length: N as u8,
        }
    }

    #[must_use]
    pub const fn opcode(&self) -> u8 {
        self.opcode
    }

    #[must_use]
    pub fn parameters(&self) -> &[u8] {
        &self.parameters[..usize::from(self.length)]
    }
}

/// One step on the reset line of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetStep {
    /// Holds the panel in reset or lets it run.
    Line { asserted: bool },
    /// Waits before the next step.
    Wait { ms: u16 },
}

/// One step on the command channel and the display link of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Waits before the next step.
    Wait { ms: u16 },
    /// Reads bytes that serve diagnostics alone.
    Read { opcode: u8, length: u8 },
    /// Sends a command.
    Write(Command),
    /// Starts the pixel stream of the display link.
    Stream,
}

const fn write<const N: usize>(opcode: u8, parameters: [u8; N]) -> Step {
    Step::Write(Command::new(opcode, parameters))
}

/// A panel brightness as a percentage of the full level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Brightness(u8);

impl Brightness {
    pub const FULL: Self = Self(100);

    /// Accepts a percentage up to 100.
    #[must_use]
    pub const fn percent(percent: u8) -> Option<Self> {
        if percent <= Self::FULL.0 {
            Some(Self(percent))
        } else {
            None
        }
    }

    /// The level that the panel takes, where 255 is full.
    #[must_use]
    pub const fn level(self) -> u8 {
        (self.0 as u16 * 255 / 100) as u8
    }

    /// The command that sets this brightness while the panel shows frames.
    #[must_use]
    pub const fn command(self) -> Command {
        Command::new(0x51, [self.level()])
    }
}

/// The steps that reset the panel through its reset line.
pub const RESET: [ResetStep; 6] = [
    ResetStep::Line { asserted: false },
    ResetStep::Wait { ms: 5 },
    ResetStep::Line { asserted: true },
    ResetStep::Wait { ms: 10 },
    ResetStep::Line { asserted: false },
    ResetStep::Wait { ms: 120 },
];

/// The number of steps that start the panel.
pub const START_STEPS: usize = 19;

/// The steps that start the panel after a reset, with the brightness that its first frame takes.
///
/// The publisher's driver stops at the first step that fails.
#[must_use]
pub const fn start(brightness: Brightness) -> [Step; START_STEPS] {
    [
        Step::Read {
            opcode: 0x04,
            length: 3,
        },
        write(0x36, [0x00]),
        write(0x3A, [0x55]),
        write(0xFE, [0x20]),
        write(0xF4, [0x5A]),
        write(0xF5, [0x59]),
        write(0xFE, [0x80]),
        write(0x03, [0x00]),
        write(0xFE, [0x00]),
        write(0x35, [0x00]),
        write(0x53, [0x20]),
        Step::Write(brightness.command()),
        write(0x63, [0xAB]),
        write(0x2A, [0x00, 0x06, 0x01, 0xD7]),
        write(0x2B, [0x00, 0x00, 0x01, 0xD1]),
        write(0x11, []),
        Step::Wait { ms: 400 },
        write(0x29, []),
        Step::Stream,
    ]
}

/// Lets the panel show the frames of the pixel stream.
pub const DISPLAY_ON: Command = Command::new(0x29, []);
/// Turns every pixel off while the pixel stream goes on.
pub const DISPLAY_OFF: Command = Command::new(0x28, []);
/// Stops the converter, the internal oscillator, and the scan of the panel, its state of least power.
pub const SLEEP_IN: Command = Command::new(0x10, []);
/// Starts the converter, the internal oscillator, and the scan of the panel again.
pub const SLEEP_OUT: Command = Command::new(0x11, []);
/// The time that the panel takes to enter or to leave its sleep, which also parts the two sleep commands.
///
/// The publisher's specification asks for 120 ms between sleep-in and sleep-out in both orders, and states that each change takes about 120 ms.
pub const SLEEP_SETTLE_MS: u16 = 120;
/// The time after either sleep command before the next command, while the supply and the clocks settle.
pub const SLEEP_COMMAND_GAP_MS: u16 = 5;

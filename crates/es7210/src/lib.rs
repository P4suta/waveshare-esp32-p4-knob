//! The register steps that capture the microphones through an ES7210 codec.
//!
//! The codec follows the clocks of the stream and takes the master clock at 256 times the sample rate.
//! The steps follow the publisher's driver, and the tests compare them with its recorded trace.
#![no_std]

/// One step of a sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Writes a value to a register.
    Write { register: u8, value: u8 },
    /// Reads a register, replaces its bits inside the mask with those of the value, and writes the result.
    Update { register: u8, mask: u8, value: u8 },
    /// Reads a register and keeps its value for a later restore.
    Keep { register: u8 },
    /// Writes the value that the last keep read to a register.
    Restore { register: u8 },
}

/// The value that an update writes after it read a register.
#[must_use]
pub const fn updated(read: u8, mask: u8, value: u8) -> u8 {
    (read & !mask) | (value & mask)
}

const fn write(register: u8, value: u8) -> Step {
    Step::Write { register, value }
}

const fn update(register: u8, mask: u8, value: u8) -> Step {
    Step::Update {
        register,
        mask,
        value,
    }
}

/// The steps that open the codec with both microphones selected.
///
/// The sequence selects the first two inputs, gives each input the gain of 30 dB, and turns the time division frame on.
/// It keeps the clock gates that the selection leaves, so the start sequence can restore them.
pub const OPEN: [Step; 33] = [
    write(0x00, 0xFF),
    write(0x00, 0x41),
    write(0x01, 0x3F),
    write(0x09, 0x30),
    write(0x0A, 0x30),
    write(0x23, 0x2A),
    write(0x22, 0x0A),
    write(0x20, 0x0A),
    write(0x21, 0x2A),
    update(0x08, 0x01, 0x00),
    write(0x40, 0x43),
    write(0x41, 0x70),
    write(0x42, 0x70),
    write(0x07, 0x20),
    write(0x02, 0xC1),
    update(0x43, 0x10, 0x00),
    update(0x44, 0x10, 0x00),
    update(0x45, 0x10, 0x00),
    update(0x46, 0x10, 0x00),
    write(0x4B, 0xFF),
    write(0x4C, 0xFF),
    update(0x01, 0x0B, 0x00),
    write(0x4B, 0x00),
    update(0x43, 0x10, 0x10),
    update(0x01, 0x0B, 0x00),
    write(0x4B, 0x00),
    update(0x44, 0x10, 0x10),
    update(0x43, 0x0F, 0x0A),
    update(0x44, 0x0F, 0x0A),
    update(0x45, 0x0F, 0x0A),
    update(0x46, 0x0F, 0x0A),
    write(0x12, 0x02),
    Step::Keep { register: 0x01 },
];

/// The steps that give the stream the sample width of 16 bits and the standard frame format.
pub const FORMAT: [Step; 2] = [update(0x11, 0xE0, 0x60), update(0x11, 0x03, 0x00)];

/// The steps that power the input path, select both microphones again, and end the silence of every input last.
pub const START: [Step; 24] = [
    Step::Restore { register: 0x01 },
    write(0x06, 0x00),
    write(0x40, 0x43),
    write(0x47, 0x08),
    write(0x48, 0x08),
    write(0x49, 0x08),
    write(0x4A, 0x08),
    update(0x43, 0x10, 0x00),
    update(0x44, 0x10, 0x00),
    update(0x45, 0x10, 0x00),
    update(0x46, 0x10, 0x00),
    write(0x4B, 0xFF),
    write(0x4C, 0xFF),
    update(0x01, 0x0B, 0x00),
    write(0x4B, 0x00),
    update(0x43, 0x10, 0x10),
    update(0x01, 0x0B, 0x00),
    write(0x4B, 0x00),
    update(0x44, 0x10, 0x10),
    write(0x40, 0x43),
    write(0x00, 0x71),
    write(0x00, 0x41),
    update(0x15, 0x03, 0x00),
    update(0x14, 0x03, 0x00),
];

/// The steps that silence every input first and then power the input path down.
pub const STOP: [Step; 11] = [
    update(0x15, 0x03, 0x03),
    update(0x14, 0x03, 0x03),
    write(0x47, 0xFF),
    write(0x48, 0xFF),
    write(0x49, 0xFF),
    write(0x4A, 0xFF),
    write(0x4B, 0xFF),
    write(0x4C, 0xFF),
    write(0x40, 0xC0),
    write(0x01, 0x7F),
    write(0x06, 0x07),
];

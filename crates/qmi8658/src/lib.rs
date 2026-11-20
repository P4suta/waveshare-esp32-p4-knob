//! The registers of a QMI8658 motion sensor that the accelerometer of the publisher's example takes.
//!
//! The example writes three control registers and then reads six sample bytes, each read in one transfer with a repeated start.
#![no_std]

/// The register that names the chip.
pub const IDENTITY_REGISTER: u8 = 0x00;
/// The identity that the publisher's example expects.
pub const IDENTITY: u8 = 0x05;

const CTRL1: u8 = 0x02;
const CTRL2: u8 = 0x03;
const CTRL7: u8 = 0x08;
/// Control 1 with addresses that advance on each byte and samples with the low byte first.
const AUTO_INCREMENT_LITTLE_ENDIAN: u8 = 0x40;
/// The full-scale field of Control 2, bits 6 to 4.
const RANGE_FIELD: u8 = 0x70;
/// The full-scale value of ±8 g.
const RANGE_8G: u8 = 0b010 << 4;
/// The output rate value of 1000 Hz in bits 3 to 0 of Control 2, as the QMI8658C data sheet maps it.
///
/// The publisher's example writes the same value and names it 250 Hz, which the data sheet gives to `0x05`.
const RATE_1000_HZ: u8 = 0x03;
/// Control 7 with the accelerometer on.
const ACCELEROMETER_ON: u8 = 0x01;

/// The register writes of the publisher's example, in its order, each as the register and its value.
pub const SETUP: [[u8; 2]; 3] = [
    [CTRL1, AUTO_INCREMENT_LITTLE_ENDIAN],
    [CTRL2, RANGE_8G | RATE_1000_HZ],
    [CTRL7, ACCELEROMETER_ON],
];

/// The first register of a sample, the low byte of the X axis.
pub const SAMPLE_START: u8 = 0x35;
/// The bytes of one sample: X, Y, and Z, each in two bytes with the low byte first.
pub const SAMPLE_BYTES: usize = 6;

/// The counts of one standard gravity in the ±8 g range that the setup selects.
pub const COUNTS_PER_G: u16 = 32_768 / 8;

const _: () = assert!(
    SETUP[1][1] & RANGE_FIELD == RANGE_8G,
    "the counts of one standard gravity follow the range of the setup"
);

/// One reading of the accelerometer in counts along each axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub x: i16,
    pub y: i16,
    pub z: i16,
}

/// The reading of the bytes from [`SAMPLE_START`] on.
#[must_use]
pub const fn sample(bytes: [u8; SAMPLE_BYTES]) -> Sample {
    let [x_low, x_high, y_low, y_high, z_low, z_high] = bytes;
    Sample {
        x: i16::from_le_bytes([x_low, x_high]),
        y: i16::from_le_bytes([y_low, y_high]),
        z: i16::from_le_bytes([z_low, z_high]),
    }
}

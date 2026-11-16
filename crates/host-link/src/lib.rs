//! The messages between a host and the device, and the frames that carry them over a serial channel.
#![no_std]

pub mod cobs;
pub mod crc;
pub mod frame;
pub mod message;

/// The output has no room for the bytes of an encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room;

/// The length of the longest frame, which a decoder buffer has to hold.
pub const FRAME_CAPACITY: usize = frame::capacity(message::PAYLOAD_CAPACITY);

//! A frame holds a stuffed payload with its check, and one zero ends it.

use crate::{
    Room,
    cobs::{CobsFault, Encoder, decode_in_place},
    crc::crc32,
};

/// The bytes of the check at the end of each payload.
const CHECK_BYTES: usize = 4;

/// The length of the longest frame of a payload of `payload` bytes, with its ending zero.
#[must_use]
pub const fn capacity(payload: usize) -> usize {
    crate::cobs::encoded_capacity(payload + CHECK_BYTES) + 1
}

/// Why a frame carries no payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameFault {
    /// The frame outgrew the buffer of the decoder, which drops it up to its ending zero.
    Overlong,
    /// A block of the stuffing holds a zero or runs past the frame.
    Cobs(CobsFault),
    /// The frame holds no payload byte before its check.
    Short,
    /// The check differs from the check of the payload.
    Checksum,
}

/// What one byte of a stream completed.
#[derive(Debug, PartialEq, Eq)]
pub enum Feed<'s> {
    /// The frame continues, or the byte ended nothing.
    Pending,
    /// The byte ended a frame with this payload.
    Frame(&'s [u8]),
    /// The byte ended or overfilled a frame that carries no payload.
    Fault(FrameFault),
}

/// Writes the frame of a payload and returns its length.
///
/// # Errors
///
/// Returns [`Room`] when the output is shorter than the frame.
pub fn encode(payload: &[u8], out: &mut [u8]) -> Result<usize, Room> {
    let check = crc32(payload).to_le_bytes();
    let mut encoder = Encoder::new(out);
    for &byte in payload.iter().chain(&check) {
        encoder.push(byte)?;
    }
    let length = encoder.finish()?;
    *out.get_mut(length).ok_or(Room)? = 0;
    Ok(length + 1)
}

/// Collects the bytes of a stream into frames in a buffer that its owner provides.
#[derive(Debug)]
pub struct Decoder<'b> {
    buffer: &'b mut [u8],
    length: usize,
    /// The decoder drops the bytes of an overlong frame up to its ending zero.
    dropping: bool,
}

impl<'b> Decoder<'b> {
    /// Starts at the beginning of a frame.
    pub const fn new(buffer: &'b mut [u8]) -> Self {
        Self {
            buffer,
            length: 0,
            dropping: false,
        }
    }

    /// Forgets the frame that the stream began, so the next byte starts a frame.
    pub const fn reset(&mut self) {
        self.length = 0;
        self.dropping = false;
    }

    /// Takes the next byte of the stream.
    pub fn feed(&mut self, byte: u8) -> Feed<'_> {
        if byte != 0 {
            if self.dropping {
                return Feed::Pending;
            }
            return match self.buffer.get_mut(self.length) {
                Some(slot) => {
                    *slot = byte;
                    self.length += 1;
                    Feed::Pending
                }
                None => {
                    self.dropping = true;
                    self.length = 0;
                    Feed::Fault(FrameFault::Overlong)
                }
            };
        }
        if core::mem::take(&mut self.dropping) {
            return Feed::Pending;
        }
        let length = core::mem::take(&mut self.length);
        if length == 0 {
            return Feed::Pending;
        }
        let Some(stuffed) = self.buffer.get_mut(..length) else {
            return Feed::Fault(FrameFault::Overlong);
        };
        let decoded = match decode_in_place(stuffed) {
            Ok(decoded) => decoded,
            Err(fault) => return Feed::Fault(FrameFault::Cobs(fault)),
        };
        let stuffed: &[u8] = stuffed;
        let Some(payload_length) = decoded.checked_sub(CHECK_BYTES).filter(|&bytes| bytes > 0)
        else {
            return Feed::Fault(FrameFault::Short);
        };
        let (payload, rest) = stuffed.split_at(payload_length);
        let check = match rest {
            [first, second, third, fourth, ..] => {
                u32::from_le_bytes([*first, *second, *third, *fourth])
            }
            _ => return Feed::Fault(FrameFault::Short),
        };
        if crc32(payload) == check {
            Feed::Frame(payload)
        } else {
            Feed::Fault(FrameFault::Checksum)
        }
    }
}

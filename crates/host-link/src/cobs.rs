//! Consistent overhead byte stuffing, which removes every zero from a payload so a zero can end a frame.

use crate::Room;

/// Why a stuffed block fails to decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CobsFault {
    /// A zero appears inside the stuffed bytes.
    Zero,
    /// A block runs past the end of the stuffed bytes.
    Truncated,
}

/// The longest block holds 254 bytes, and its code is `0xFF`.
const FULL_CODE: u8 = 0xFF;

/// The length of the longest stuffing of `length` bytes.
#[must_use]
pub const fn encoded_capacity(length: usize) -> usize {
    length + length / 254 + 1
}

/// Stuffs bytes one at a time into an output.
pub(crate) struct Encoder<'o> {
    out: &'o mut [u8],
    /// Where the code of the open block goes.
    code_at: usize,
    write: usize,
    code: u8,
    /// A full block closed, and the next byte opens a block.
    closed: bool,
}

impl<'o> Encoder<'o> {
    pub(crate) const fn new(out: &'o mut [u8]) -> Self {
        Self {
            out,
            code_at: 0,
            write: 1,
            code: 1,
            closed: false,
        }
    }

    pub(crate) fn push(&mut self, byte: u8) -> Result<(), Room> {
        if self.closed {
            self.closed = false;
            self.open();
        }
        if byte == 0 {
            self.close()?;
            self.open();
            return Ok(());
        }
        *self.out.get_mut(self.write).ok_or(Room)? = byte;
        self.write += 1;
        self.code += 1;
        if self.code == FULL_CODE {
            self.close()?;
            self.closed = true;
        }
        Ok(())
    }

    /// Writes the code of the last block and returns the stuffed length.
    pub(crate) fn finish(mut self) -> Result<usize, Room> {
        if !self.closed {
            self.close()?;
        }
        Ok(self.write)
    }

    fn close(&mut self) -> Result<(), Room> {
        *self.out.get_mut(self.code_at).ok_or(Room)? = self.code;
        Ok(())
    }

    fn open(&mut self) {
        self.code_at = self.write;
        self.write += 1;
        self.code = 1;
    }
}

/// Stuffs the input into the output and returns the stuffed length.
///
/// # Errors
///
/// Returns [`Room`] when the output is shorter than the stuffing.
pub fn encode(input: &[u8], out: &mut [u8]) -> Result<usize, Room> {
    let mut encoder = Encoder::new(out);
    for &byte in input {
        encoder.push(byte)?;
    }
    encoder.finish()
}

/// Removes the stuffing in place and returns the length of the payload at the start of the buffer.
///
/// The payload never outgrows the stuffed bytes before it, so each write lands on a byte that the decoder already read.
///
/// # Errors
///
/// Returns a fault for a zero inside the buffer and for a block that runs past its end.
pub fn decode_in_place(buffer: &mut [u8]) -> Result<usize, CobsFault> {
    let mut read = 0;
    let mut write = 0;
    while let Some(&code) = buffer.get(read) {
        if code == 0 {
            return Err(CobsFault::Zero);
        }
        read += 1;
        let end = read + usize::from(code) - 1;
        if end > buffer.len() {
            return Err(CobsFault::Truncated);
        }
        while read < end {
            let byte = buffer.get(read).copied().ok_or(CobsFault::Truncated)?;
            if byte == 0 {
                return Err(CobsFault::Zero);
            }
            *buffer.get_mut(write).ok_or(CobsFault::Truncated)? = byte;
            read += 1;
            write += 1;
        }
        if code != FULL_CODE && read < buffer.len() {
            *buffer.get_mut(write).ok_or(CobsFault::Truncated)? = 0;
            write += 1;
        }
    }
    Ok(write)
}

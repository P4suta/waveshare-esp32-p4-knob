//! Placeholders for the ports whose adapters later work adds.

use core::future::pending;
use device_runtime::ports::{ByteLink, LinkLost};

/// A serial channel that no program on the host ever holds, until the serial adapter fills the port.
pub struct NoSerial;

impl ByteLink for NoSerial {
    async fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, LinkLost> {
        pending().await
    }

    async fn write(&mut self, _bytes: &[u8]) -> Result<(), LinkLost> {
        Err(LinkLost)
    }
}

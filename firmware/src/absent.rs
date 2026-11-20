//! The types that fill a port until later work adds its adapter, each named with that work in the peripheral registry.

use crate::bus::Bus;
use device_runtime::ports::{CaptureFault, CaptureIo};

/// The input codec before the issue of its transfers adds them.
///
/// Every register refuses, so the bus task opens no input codec, and the microphones page shows a failed input path.
impl CaptureIo for Bus {
    fn write(&mut self, _register: u8, _value: u8) -> Result<(), CaptureFault> {
        Err(CaptureFault)
    }

    fn read(&mut self, _register: u8) -> Result<u8, CaptureFault> {
        Err(CaptureFault)
    }
}

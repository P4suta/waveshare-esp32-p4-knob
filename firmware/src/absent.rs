//! The types that fill a port until later work adds its adapter, each named with that work in the peripheral registry.

use crate::bus::Bus;
use device_runtime::ports::{AudioIo, PlaybackFault, PlaybackIo};

/// The playback codec before the audio adapter issue adds its transfers.
///
/// Every register refuses, so the bus task opens no codec, and the board keeps the amplifier off.
impl PlaybackIo for Bus {
    fn write(&mut self, _register: u8, _value: u8) -> Result<(), PlaybackFault> {
        Err(PlaybackFault)
    }

    fn read(&mut self, _register: u8) -> Result<u8, PlaybackFault> {
        Err(PlaybackFault)
    }

    fn amplify(&mut self, _on: bool) {}
}

/// The stream before the audio adapter issue adds its driver, so it takes no sample.
pub struct NoAudio;

impl AudioIo for NoAudio {
    fn play(&mut self, _samples: &[i16]) -> usize {
        0
    }
}

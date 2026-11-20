//! The card slot behind the card component.

use crate::ffi::card::{self, CardWiring};
use device_core::diagnostics::CardAnswer;
use device_runtime::ports::CardIo;
use esp_idf_svc::hal::gpio::{AnyIOPin, Pin};
use p4knob_bsp::card::REGULATOR_CHANNEL;

/// The card slot, which holds its six wires so that no other driver takes them.
///
/// The card slot shares the regulator channel and the card host with the coprocessor link, and the supply component lets both hold one claim of the channel.
pub struct SdCard {
    wiring: CardWiring,
    _clock: AnyIOPin<'static>,
    _command: AnyIOPin<'static>,
    _data: [AnyIOPin<'static>; 4],
}

impl SdCard {
    #[must_use]
    pub fn new(
        clock: AnyIOPin<'static>,
        command: AnyIOPin<'static>,
        data: [AnyIOPin<'static>; 4],
    ) -> Self {
        let wiring = CardWiring::new(
            clock.pin(),
            command.pin(),
            data.each_ref().map(Pin::pin),
            REGULATOR_CHANNEL,
        );
        Self {
            wiring,
            _clock: clock,
            _command: command,
            _data: data,
        }
    }
}

impl CardIo for SdCard {
    fn check(&mut self) -> CardAnswer {
        card::check(&self.wiring)
    }
}

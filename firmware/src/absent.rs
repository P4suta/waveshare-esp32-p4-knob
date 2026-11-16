//! The types that fill a port until later work adds its adapter, each named with that work in the peripheral registry.

use device_core::diagnostics::CardAnswer;
use device_runtime::ports::CardIo;

/// The card slot before the card adapter issue adds the bus driver, so every check answers that no card answered.
pub struct NoCard;

impl CardIo for NoCard {
    fn check(&mut self) -> CardAnswer {
        CardAnswer::Silent
    }
}

//! The card slot, whose signals take their supply from a regulator channel that the coprocessor link shares.

/// The regulator channel that supplies the card signals and the coprocessor link together.
///
/// The board helper of the publisher claims this channel when the card runs without the wireless link.
pub const REGULATOR_CHANNEL: u8 = 4;

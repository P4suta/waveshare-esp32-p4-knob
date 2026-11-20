//! The write of an app image over the host link, after which the device starts the image.

use crate::client::{Client, ClientFault, Transport};
use device_core::update::PREFIX_BYTES;
use host_link::message::{CHUNK_LIMIT, Refusal};
use std::fmt;

/// The step of an update that the device refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The opening of the update with the length of the image.
    Open,
    /// The chunk that starts at this offset of the image.
    Chunk { offset: u32 },
    /// The end of the image.
    Finish,
}

impl fmt::Display for Step {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open => formatter.write_str("the update"),
            Self::Chunk { offset } => write!(formatter, "the chunk at offset {offset}"),
            Self::Finish => formatter.write_str("the end of the image"),
        }
    }
}

/// Why an update failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateFault {
    /// The image holds this many bytes, more than the length of an update names.
    Long(usize),
    /// The device refused a step of the update.
    Refused { step: Step, reason: Refusal },
    /// The channel failed, or the device gave no answer to a step.
    Client(ClientFault),
}

impl fmt::Display for UpdateFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Long(length) => write!(
                formatter,
                "the image holds {length} bytes, and an update names at most {} bytes",
                u32::MAX
            ),
            Self::Refused { step, reason } => {
                write!(formatter, "the device refused {step}, because ")?;
                because(formatter, *step, *reason)
            }
            Self::Client(fault) => fault.fmt(formatter),
        }
    }
}

impl std::error::Error for UpdateFault {}

/// Writes why the device refused a step.
fn because(formatter: &mut fmt::Formatter<'_>, step: Step, reason: Refusal) -> fmt::Result {
    match reason {
        Refusal::Image => formatter.write_str(
            "the update check refuses its first bytes for the chip revision of the device",
        ),
        Refusal::Order => formatter.write_str("the image so far ends at another offset"),
        Refusal::Length => match step {
            Step::Open => write!(
                formatter,
                "an image holds at least the {PREFIX_BYTES} bytes that the update check reads"
            ),
            Step::Chunk { .. } => {
                formatter.write_str("the chunk ends past the length of the update")
            }
            Step::Finish => {
                formatter.write_str("the image holds fewer bytes than the length of the update")
            }
        },
        Refusal::Closed => formatter.write_str("it holds no open update"),
        Refusal::Store => formatter.write_str("its update slot failed, and no update stays open"),
        Refusal::Format => formatter.write_str("it reads another format of the host link"),
        Refusal::Slot | Refusal::Record | Refusal::Unexpected | Refusal::Dial | Refusal::Gauge => {
            formatter.write_str("it takes no such message from a host")
        }
    }
}

/// Opens an update with the length of the image, sends the image in chunks of up to [`CHUNK_LIMIT`] bytes, and ends it.
///
/// Each chunk fills one message at most and waits for the confirmation of the device before the next one leaves.
///
/// # Errors
///
/// Returns an image too long for an update, the first refusal of the device with its step, and a failed channel or a missing answer.
pub fn send<T: Transport>(client: &mut Client<T>, image: &[u8]) -> Result<(), UpdateFault> {
    let length = u32::try_from(image.len()).map_err(|_| UpdateFault::Long(image.len()))?;
    client
        .open_update(length)
        .map_err(|fault| refused(Step::Open, fault))?;
    let mut offset = 0_u32;
    for chunk in image.chunks(CHUNK_LIMIT) {
        client
            .send_chunk(offset, chunk)
            .map_err(|fault| refused(Step::Chunk { offset }, fault))?;
        offset = offset.saturating_add(u32::try_from(chunk.len()).unwrap_or(u32::MAX));
    }
    client
        .finish_update()
        .map_err(|fault| refused(Step::Finish, fault))
}

/// Names the step of a refusal of the device, and passes every other fault on.
fn refused(step: Step, fault: ClientFault) -> UpdateFault {
    match fault {
        ClientFault::Refused(reason) => UpdateFault::Refused { step, reason },
        ClientFault::Channel(_)
        | ClientFault::Silent
        | ClientFault::Slot(_)
        | ClientFault::Record => UpdateFault::Client(fault),
    }
}

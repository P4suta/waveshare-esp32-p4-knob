//! The write of a profile, which restarts the device, and the read back that confirms it.

use crate::client::{Client, ClientFault, Transport, Welcome};
use std::fmt;

/// Why an apply failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyFault {
    /// The device refused the write or failed a request after its return.
    Client(ClientFault),
    /// The device never returned after the write.
    Gone,
    /// The slot holds another record than the written one.
    Mismatch(u8),
}

impl fmt::Display for ApplyFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Client(fault) => fault.fmt(formatter),
            Self::Gone => formatter.write_str("the device never returned after the write"),
            Self::Mismatch(slot) => write!(
                formatter,
                "slot {slot} holds another profile after the write"
            ),
        }
    }
}

impl std::error::Error for ApplyFault {}

/// Writes a record into a slot, waits for the device to return, and reads the slot back.
///
/// `reopen` opens the channel again after the restart and gives a client whose greeting the device answered.
///
/// # Errors
///
/// Returns a fault for a refused write, a device that never returns, and another record in the slot.
pub fn apply<T: Transport>(
    client: Client<T>,
    slot: u8,
    record: &[u8],
    mut reopen: impl FnMut() -> Option<Client<T>>,
) -> Result<Welcome, ApplyFault> {
    let mut client = client;
    match client.write(slot, record) {
        // The device can restart before its confirmation leaves, so the read back decides.
        Ok(()) | Err(ClientFault::Silent | ClientFault::Channel(_)) => {}
        Err(fault) => return Err(ApplyFault::Client(fault)),
    }
    drop(client);
    let mut client = reopen().ok_or(ApplyFault::Gone)?;
    let stored = client.read(slot).map_err(ApplyFault::Client)?;
    if stored != record {
        return Err(ApplyFault::Mismatch(slot));
    }
    client.hello().map_err(ApplyFault::Client)
}

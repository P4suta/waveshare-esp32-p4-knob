//! The profiles of the slots, the buffers of the host link, and the end of a run.

use crate::ports::ProfileStore;
use device_core::{
    binding::Profile,
    profile::{self, RECORD_CAPACITY},
};
use host_link::{
    FRAME_CAPACITY,
    message::{Filled, PAYLOAD_CAPACITY, RECORD_LIMIT, Slot},
};

/// The number of profile slots.
pub const SLOTS: usize = Slot::COUNT as usize;

const _: () = assert!(
    RECORD_CAPACITY <= RECORD_LIMIT,
    "a host message has to carry the longest profile record"
);

const _: () = assert!(
    SLOTS == profile::SLOTS,
    "the host link names each profile slot of the core"
);

/// The profiles of the slots, which the tasks share read only.
#[derive(Debug, Clone, Copy)]
pub struct Slots<'a> {
    profiles: &'a [Option<Profile>],
    first: &'a Profile,
}

impl<'a> Slots<'a> {
    /// Takes one entry for each slot, and the first slot has to hold a profile.
    #[must_use]
    pub fn new(profiles: &'a [Option<Profile>]) -> Option<Self> {
        let first = profiles.first()?.as_ref()?;
        (profiles.len() == SLOTS).then_some(Self { profiles, first })
    }

    /// The profile in a slot.
    #[must_use]
    pub fn get(&self, slot: u8) -> Option<&'a Profile> {
        self.profiles.get(usize::from(slot))?.as_ref()
    }

    /// The profile of the first slot, which every run holds.
    #[must_use]
    pub const fn first(&self) -> &'a Profile {
        self.first
    }

    /// Which slots hold a profile.
    #[must_use]
    pub fn filled(&self) -> Filled {
        let mut filled = [false; SLOTS];
        for (full, profile) in filled.iter_mut().zip(self.profiles) {
            *full = profile.is_some();
        }
        filled
    }
}

/// Reads the profile of a slot from the store, or none when the slot holds no valid record.
pub fn stored(
    store: &mut impl ProfileStore,
    slot: u8,
    record: &mut [u8; RECORD_CAPACITY],
) -> Option<Profile> {
    let length = store.load(slot, record).ok()?;
    profile::decode(record.get(..length)?).ok()
}

/// The buffers of the host link, which the board lends so the future of the tasks stays small.
pub struct LinkMemory<'a> {
    /// The frame that the decoder collects.
    pub frame: &'a mut [u8; FRAME_CAPACITY],
    /// The frame of a message to the host.
    pub out: &'a mut [u8; FRAME_CAPACITY],
    /// A message to the host before its frame.
    pub payload: &'a mut [u8; PAYLOAD_CAPACITY],
    /// The record of a profile that the host reads.
    pub record: &'a mut [u8; RECORD_CAPACITY],
}

/// The run ended because the profile store took a profile, so the board has to start again with the new set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Restart;

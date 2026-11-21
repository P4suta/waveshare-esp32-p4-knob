//! The hosts of the radio: the address that each host slot advertises, the bond that each slot keeps, and the steps of a choice and a pairing.
//!
//! The pinned Bluetooth stack keys each bond by the address of the peer, so one peer holds one slot at most.

use crate::{
    record::{self, CHECKSUM_BYTES, HEADER_BYTES, RecordFault},
    settings::RadioHost,
};

/// The start of a record of the hosts.
pub const MAGIC: [u8; 4] = *b"P4KH";
/// The layout of a record of the hosts.
pub const FORMAT: u8 = 1;
/// The bytes of one slot in a record: the pairing count, whether a peer bonded, whether its address is random, and the address.
const SLOT_BYTES: usize = 9;
/// The bytes of a record of the hosts.
pub const RECORD_CAPACITY: usize =
    HEADER_BYTES + RadioHost::ALL.len() * SLOT_BYTES + CHECKSUM_BYTES;
/// The highest two bits of a static random address, which hold ones.
const STATIC_BITS: u8 = 0xC0;

/// A peer that bonded with a slot, by the identity address that the stack keeps its bond under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peer {
    /// The address is a random one rather than a public one.
    pub random: bool,
    pub address: [u8; 6],
}

/// The pairing count of one slot and the peer that bonded with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Slot {
    pub count: u8,
    pub peer: Option<Peer>,
}

/// The slots of the three hosts, in the order of [`RadioHost::ALL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hosts {
    pub slots: [Slot; 3],
}

/// The place of a host in the slots.
const fn index(host: RadioHost) -> usize {
    match host {
        RadioHost::First => 0,
        RadioHost::Second => 1,
        RadioHost::Third => 2,
    }
}

/// Writes the hosts as one record and returns its length.
///
/// # Errors
///
/// Returns [`RecordFault::Room`] when the output is shorter than the record.
pub fn encode(hosts: &Hosts, out: &mut [u8]) -> Result<usize, RecordFault> {
    record::write(out, MAGIC, FORMAT, |writer| {
        for slot in &hosts.slots {
            writer.byte(slot.count);
            match slot.peer {
                Some(peer) => {
                    writer.byte(1);
                    writer.byte(u8::from(peer.random));
                    writer.bytes(&peer.address);
                }
                None => writer.bytes(&[0; SLOT_BYTES - 1]),
            }
        }
    })
}

/// Reads a flag byte that holds zero or one.
fn flag(byte: u8) -> Result<bool, RecordFault> {
    match byte {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(RecordFault::Tag(other)),
    }
}

/// Reads one record of the hosts.
///
/// # Errors
///
/// Returns the first fault of the envelope, then of the slots in record order.
/// A flag other than zero or one gives [`RecordFault::Tag`].
pub fn decode(bytes: &[u8]) -> Result<Hosts, RecordFault> {
    let mut reader = record::open(bytes, MAGIC, FORMAT)?;
    let mut hosts = Hosts::default();
    for slot in &mut hosts.slots {
        let count = reader.byte()?;
        let bonded = flag(reader.byte()?)?;
        let random = flag(reader.byte()?)?;
        let address: [u8; 6] = reader
            .bytes(6)?
            .try_into()
            .map_err(|_| RecordFault::Truncated)?;
        *slot = Slot {
            count,
            peer: bonded.then_some(Peer { random, address }),
        };
    }
    reader.finish()?;
    Ok(hosts)
}

/// The static random address that a slot advertises at a pairing count.
///
/// The slot and the count move two bytes of the chip address, so each slot and count advertises its own address.
#[must_use]
pub const fn address(chip: [u8; 6], host: RadioHost, count: u8) -> [u8; 6] {
    let [high, second, third, fourth, fifth, low] = chip;
    let mut moved = [
        (high & !STATIC_BITS) | STATIC_BITS,
        second,
        third,
        fourth ^ host.number(),
        fifth ^ count,
        low,
    ];
    // The random part below the two highest bits may be neither all zeros nor all ones.
    let zeros = moved[0] & !STATIC_BITS == 0
        && moved[1] == 0
        && moved[2] == 0
        && moved[3] == 0
        && moved[4] == 0
        && moved[5] == 0;
    let ones = moved[0] == 0xFF
        && moved[1] == 0xFF
        && moved[2] == 0xFF
        && moved[3] == 0xFF
        && moved[4] == 0xFF
        && moved[5] == 0xFF;
    if zeros || ones {
        moved[5] ^= 1;
    }
    moved
}

/// What the radio advertises: the address of the chosen slot and whether hosts that look for a new device find it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Advertisement {
    pub address: [u8; 6],
    pub discoverable: bool,
}

/// What reached the radio from the runtime or the stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioEvent {
    /// The runtime chose a host.
    Choose(RadioHost),
    /// The runtime asked to pair a new host in the place of the chosen one.
    Pair,
    /// A central connected.
    Connected,
    /// A central connected to an advertising that a later choice or pairing replaced, so the link met the earlier state.
    StaleCentral,
    /// The link to the central dropped.
    Disconnected,
    /// The central asked to pair.
    SecurityRequest,
    /// The link to a peer became secure, with the identity address that the stack keeps its bond under.
    Secured(Peer),
    /// The link failed to become secure.
    Unsecured,
}

/// What the adapter does for the radio after an event, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioAsk {
    /// Drops the link to the central.
    Disconnect,
    /// Stops any advertising, sets the address, and advertises.
    Advertise(Advertisement),
    /// Answers the pairing request of the central.
    Accept(bool),
    /// Writes the hosts to the store.
    Keep(Hosts),
    /// Removes the bond of a peer from the stack.
    Forget(Peer),
    /// Reports whether the chosen host can take reports.
    Link(bool),
}

/// The asks of one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadioAsks {
    asks: [RadioAsk; 3],
    count: usize,
}

impl RadioAsks {
    const NONE: Self = Self {
        asks: [RadioAsk::Disconnect; 3],
        count: 0,
    };

    fn push(&mut self, ask: RadioAsk) {
        if let Some(slot) = self.asks.get_mut(self.count) {
            *slot = ask;
            self.count += 1;
        }
    }

    #[must_use]
    pub fn as_slice(&self) -> &[RadioAsk] {
        self.asks.get(..self.count).unwrap_or(&self.asks)
    }
}

/// The radio: the hosts, the chosen one, and the state of the link to it.
///
/// An empty slot and a pairing accept a new host, and a slot with a bond accepts its peer alone.
/// A pairing advertises the next count of the slot, so the earlier host can't reconnect into it, and the earlier bond stays until a new host bonds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Radio {
    chip: [u8; 6],
    hosts: Hosts,
    chosen: RadioHost,
    /// The runtime asked to pair a new host in the place of the chosen one.
    pairing: bool,
    /// A central holds the link.
    connected: bool,
    /// The chosen host holds a secure link and can take reports.
    secured: bool,
    /// The radio asked to drop the link, so a security event of that link changes nothing until its loss.
    dropping: bool,
    /// The radio advertises nothing until the runtime chooses, so the first choice advertises even the slot that the radio started with.
    awaiting_choice: bool,
}

impl Radio {
    #[must_use]
    pub const fn new(chip: [u8; 6], hosts: Hosts, chosen: RadioHost) -> Self {
        Self {
            chip,
            hosts,
            chosen,
            pairing: false,
            connected: false,
            secured: false,
            dropping: false,
            awaiting_choice: true,
        }
    }

    #[must_use]
    pub const fn hosts(&self) -> Hosts {
        self.hosts
    }

    const fn slot(&self) -> Slot {
        self.hosts.slots[index(self.chosen)]
    }

    /// Whether the chosen slot accepts a new host.
    const fn accepting(&self) -> bool {
        self.pairing || self.slot().peer.is_none()
    }

    /// The count that the chosen slot advertises, which a pairing moves on by one.
    const fn count(&self) -> u8 {
        self.slot().count.wrapping_add(self.pairing as u8)
    }

    /// What the radio advertises while no central holds the link.
    #[must_use]
    pub const fn advertisement(&self) -> Advertisement {
        Advertisement {
            address: address(self.chip, self.chosen, self.count()),
            discoverable: self.accepting(),
        }
    }

    /// Takes one event and returns what the adapter has to do.
    pub fn take(&mut self, event: RadioEvent) -> RadioAsks {
        let mut asks = RadioAsks::NONE;
        match event {
            RadioEvent::Choose(host)
                if host == self.chosen && !self.pairing && !self.awaiting_choice => {}
            RadioEvent::Choose(host) => {
                self.chosen = host;
                self.pairing = false;
                self.awaiting_choice = false;
                self.moved(&mut asks);
            }
            RadioEvent::Pair => {
                self.pairing = true;
                self.awaiting_choice = false;
                self.moved(&mut asks);
            }
            RadioEvent::Connected => self.connected = true,
            RadioEvent::StaleCentral => {
                self.connected = true;
                self.drop_link(&mut asks);
            }
            RadioEvent::Disconnected => {
                if self.secured {
                    asks.push(RadioAsk::Link(false));
                }
                self.connected = false;
                self.secured = false;
                self.dropping = false;
                asks.push(RadioAsk::Advertise(self.advertisement()));
            }
            RadioEvent::SecurityRequest if self.dropping => asks.push(RadioAsk::Accept(false)),
            RadioEvent::SecurityRequest => asks.push(RadioAsk::Accept(self.accepting())),
            RadioEvent::Secured(_) | RadioEvent::Unsecured if self.dropping => {}
            RadioEvent::Secured(peer) if self.accepting() => self.bond(peer, &mut asks),
            RadioEvent::Secured(peer) if self.slot().peer == Some(peer) => {
                self.secured = true;
                asks.push(RadioAsk::Link(true));
            }
            RadioEvent::Secured(_) => self.drop_link(&mut asks),
            RadioEvent::Unsecured if self.connected => self.drop_link(&mut asks),
            RadioEvent::Unsecured => {}
        }
        asks
    }

    /// Asks to drop the link, which secures nothing until its loss.
    fn drop_link(&mut self, asks: &mut RadioAsks) {
        if self.secured {
            asks.push(RadioAsk::Link(false));
        }
        self.secured = false;
        self.dropping = true;
        asks.push(RadioAsk::Disconnect);
    }

    /// Drops the link before the radio moves, or advertises the moved slot at once without a link.
    ///
    /// The advertising of a moved slot waits for the loss that the disconnect asks for.
    fn moved(&mut self, asks: &mut RadioAsks) {
        if self.connected {
            self.drop_link(asks);
        } else {
            asks.push(RadioAsk::Advertise(self.advertisement()));
        }
    }

    /// Keeps a new bond in the chosen slot, which drops the earlier bond of the slot and the peer from any other slot.
    fn bond(&mut self, peer: Peer, asks: &mut RadioAsks) {
        let chosen = index(self.chosen);
        let earlier = self.slot().peer;
        let count = self.count();
        for (place, slot) in self.hosts.slots.iter_mut().enumerate() {
            if place == chosen {
                *slot = Slot {
                    count,
                    peer: Some(peer),
                };
            } else if slot.peer == Some(peer) {
                slot.peer = None;
            }
        }
        self.pairing = false;
        self.secured = true;
        if let Some(earlier) = earlier.filter(|earlier| *earlier != peer) {
            asks.push(RadioAsk::Forget(earlier));
        }
        asks.push(RadioAsk::Keep(self.hosts));
        asks.push(RadioAsk::Link(true));
    }
}

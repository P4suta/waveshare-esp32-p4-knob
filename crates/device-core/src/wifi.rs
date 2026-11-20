//! Wi-Fi credentials whose bytes leave the core through [`Credentials::reveal`] and [`encode`] alone.
//!
//! A network name holds 1 to 32 octets other than zero.
//! The [802.11-2020 management information base](https://www.ieee802.org/11/MIB/802.11-2020mib.txt) gives `dot11DesiredSSID` 0 to 32 octets, and a name without an octet there stands for every network.
//! The station configuration of the framework holds a name of 32 bytes without its length, so a zero octet would end the name there.
//! A passphrase holds 8 to 63 characters from 32 to 126, or a raw key as 64 hexadecimal digits.
//! Section 4.3.5.4 of the [Wi-Fi Easy Connect Specification v3.0](https://www.wi-fi.org/system/files/Wi-Fi_Easy_Connect_Specification_v3.0.pdf) states both forms for WPA2-Personal.
//! Section 8.1 of the [WPA3 Specification v4.0](https://www.wi-fi.org/system/files/WPA3%20Specification%20v4.0.pdf) lets a password for Simultaneous Authentication of Equals (SAE) alone hold any octets.
//! The types refuse such a password outside the two forms.

use core::fmt;

use crate::record::{self, CHECKSUM_BYTES, HEADER_BYTES, RecordFault};

/// The first bytes of every credentials record.
pub const MAGIC: [u8; 4] = *b"P4KW";
/// The layout that this code writes and reads.
pub const FORMAT: u8 = 1;
/// The most octets of a network name.
pub const SSID_CAPACITY: usize = 32;
/// The fewest characters of a passphrase.
pub const SHORTEST_PASSPHRASE: usize = 8;
/// The most characters of a passphrase.
pub const LONGEST_PASSPHRASE: usize = 63;
/// The hexadecimal digits of a raw key.
pub const KEY_DIGITS: usize = 64;
/// The length of the longest record, which holds a full name and a raw key.
pub const RECORD_CAPACITY: usize =
    HEADER_BYTES + 1 + SSID_CAPACITY + 1 + 1 + KEY_DIGITS + CHECKSUM_BYTES;

/// The kind byte of a record without a passphrase.
const OPEN: u8 = 0;
/// The kind byte of a record with a passphrase.
const PROTECTED: u8 = 1;
const FIRST_CHARACTER: u8 = 0x20;
const LAST_CHARACTER: u8 = 0x7E;

/// Why octets are no network name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SsidFault {
    /// The name holds no octet, so it stands for every network rather than one.
    Empty,
    /// The name holds more than 32 octets.
    Long,
    /// The name holds a zero octet, where the station configuration of the framework would end it.
    Zero,
}

/// Why bytes are no passphrase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassphraseFault {
    /// The passphrase holds fewer than 8 characters.
    Short,
    /// The passphrase holds more than 64 characters.
    Long,
    /// A character of a passphrase lies outside the range from 32 to 126.
    Character,
    /// One of 64 characters isn't a hexadecimal digit, so they form no key.
    Digit,
}

/// The name of one network, which no debug form shows.
#[derive(PartialEq, Eq)]
pub struct Ssid {
    octets: [u8; SSID_CAPACITY],
    length: u8,
}

impl Ssid {
    /// Accepts 1 to 32 octets other than zero.
    ///
    /// # Errors
    ///
    /// Returns the fault of a name without an octet, with more than 32 octets, or with a zero octet.
    pub fn new(octets: &[u8]) -> Result<Self, SsidFault> {
        let length = match octets.len() {
            0 => return Err(SsidFault::Empty),
            length @ 1..=SSID_CAPACITY => length,
            _ => return Err(SsidFault::Long),
        };
        if octets.contains(&0) {
            return Err(SsidFault::Zero);
        }
        let mut held = [0; SSID_CAPACITY];
        held[..length].copy_from_slice(octets);
        Ok(Self {
            octets: held,
            length: length as u8,
        })
    }

    fn octets(&self) -> &[u8] {
        &self.octets[..usize::from(self.length)]
    }
}

impl fmt::Debug for Ssid {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Ssid")
            .field("length", &self.length)
            .finish_non_exhaustive()
    }
}

/// A passphrase or the digits of a raw key, which no debug form shows.
#[derive(PartialEq, Eq)]
pub struct Passphrase {
    bytes: [u8; KEY_DIGITS],
    length: u8,
}

impl Passphrase {
    /// Accepts 8 to 63 characters from 32 to 126, or 64 hexadecimal digits in either case.
    ///
    /// The bytes stay as given, so the radio adapter receives a key as its 64 digits.
    ///
    /// # Errors
    ///
    /// Returns the fault of a length that fits neither form or of a character outside its form.
    pub fn new(bytes: &[u8]) -> Result<Self, PassphraseFault> {
        let (fits, fault): (fn(&u8) -> bool, PassphraseFault) = match bytes.len() {
            0..SHORTEST_PASSPHRASE => return Err(PassphraseFault::Short),
            SHORTEST_PASSPHRASE..=LONGEST_PASSPHRASE => (is_character, PassphraseFault::Character),
            KEY_DIGITS => (u8::is_ascii_hexdigit, PassphraseFault::Digit),
            _ => return Err(PassphraseFault::Long),
        };
        if !bytes.iter().all(fits) {
            return Err(fault);
        }
        let mut held = [0; KEY_DIGITS];
        held[..bytes.len()].copy_from_slice(bytes);
        Ok(Self {
            bytes: held,
            length: bytes.len() as u8,
        })
    }

    fn bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.length)]
    }
}

impl fmt::Debug for Passphrase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Passphrase")
            .field("length", &self.length)
            .finish_non_exhaustive()
    }
}

const fn is_character(byte: &u8) -> bool {
    matches!(*byte, FIRST_CHARACTER..=LAST_CHARACTER)
}

/// What the radio adapter needs to join one network, with no passphrase for an open network.
#[derive(PartialEq, Eq)]
pub struct Credentials {
    ssid: Ssid,
    passphrase: Option<Passphrase>,
}

impl Credentials {
    /// The credentials of a network that asks for no passphrase.
    #[must_use]
    pub const fn open(ssid: Ssid) -> Self {
        Self {
            ssid,
            passphrase: None,
        }
    }

    /// The credentials of a network that takes the passphrase.
    #[must_use]
    pub const fn protected(ssid: Ssid, passphrase: Passphrase) -> Self {
        Self {
            ssid,
            passphrase: Some(passphrase),
        }
    }

    /// Hands the bytes to the radio adapter, the one consumer that needs them.
    ///
    /// No other accessor and no debug or display form shows them, and the record of [`encode`] keeps them for the store.
    #[must_use]
    pub fn reveal(&self) -> Revealed<'_> {
        Revealed {
            ssid: self.ssid.octets(),
            passphrase: self.passphrase.as_ref().map(Passphrase::bytes),
        }
    }

    /// The lengths of the name and the passphrase, which a log shows in place of their bytes.
    #[must_use]
    pub fn lengths(&self) -> Lengths {
        Lengths {
            ssid: self.ssid.length,
            passphrase: self.passphrase.as_ref().map(|passphrase| passphrase.length),
        }
    }
}

/// The lengths of credentials without their bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lengths {
    /// The octets of the network name.
    pub ssid: u8,
    /// The characters of the passphrase or the digits of the key, or none for an open network.
    pub passphrase: Option<u8>,
}

impl fmt::Debug for Credentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Credentials")
            .field("ssid", &self.ssid)
            .field("passphrase", &self.passphrase)
            .finish()
    }
}

/// The bytes of credentials for the radio adapter, without a debug form.
pub struct Revealed<'a> {
    /// The octets of the network name.
    pub ssid: &'a [u8],
    /// The characters of the passphrase or the digits of the key, or none for an open network.
    pub passphrase: Option<&'a [u8]>,
}

/// Writes the credentials as one record and returns its length.
///
/// The record holds the name and the passphrase as given, because the radio adapter needs them after a restart.
///
/// # Errors
///
/// Returns [`RecordFault::Room`] when the output is shorter than the record.
pub fn encode(credentials: &Credentials, out: &mut [u8]) -> Result<usize, RecordFault> {
    record::write(out, MAGIC, FORMAT, |writer| {
        writer.byte(credentials.ssid.length);
        writer.bytes(credentials.ssid.octets());
        match &credentials.passphrase {
            None => writer.byte(OPEN),
            Some(passphrase) => {
                writer.byte(PROTECTED);
                writer.byte(passphrase.length);
                writer.bytes(passphrase.bytes());
            }
        }
    })
}

/// Reads one credentials record through the constructors of its fields.
///
/// # Errors
///
/// Returns the first fault of the envelope, then of the fields in record order.
/// A length outside its rule gives [`RecordFault::Capacity`], and a character outside its rule gives [`RecordFault::Text`].
pub fn decode(bytes: &[u8]) -> Result<Credentials, RecordFault> {
    let mut reader = record::open(bytes, MAGIC, FORMAT)?;
    let length = reader.byte()?;
    let ssid = Ssid::new(reader.bytes(usize::from(length))?).map_err(ssid_fault)?;
    let credentials = match reader.byte()? {
        OPEN => Credentials::open(ssid),
        PROTECTED => {
            let length = reader.byte()?;
            let passphrase =
                Passphrase::new(reader.bytes(usize::from(length))?).map_err(passphrase_fault)?;
            Credentials::protected(ssid, passphrase)
        }
        kind => return Err(RecordFault::Tag(kind)),
    };
    reader.finish()?;
    Ok(credentials)
}

const fn ssid_fault(fault: SsidFault) -> RecordFault {
    match fault {
        SsidFault::Empty | SsidFault::Long => RecordFault::Capacity,
        SsidFault::Zero => RecordFault::Text,
    }
}

const fn passphrase_fault(fault: PassphraseFault) -> RecordFault {
    match fault {
        PassphraseFault::Short | PassphraseFault::Long => RecordFault::Capacity,
        PassphraseFault::Character | PassphraseFault::Digit => RecordFault::Text,
    }
}

/// The wait after the first failure of a row, in microseconds.
pub const FIRST_WAIT_US: u64 = 2_000_000;
/// The longest wait after a failure, in microseconds.
pub const LONGEST_WAIT_US: u64 = 300_000_000;
/// The wait after a synchronization that gave the time, in microseconds.
///
/// The time protocol client of the framework waits as long by default, the 3,600,000 ms of `LWIP_SNTP_UPDATE_DELAY` in release `v5.5.6`.
pub const SYNCHRONIZED_WAIT_US: u64 = 3_600_000_000;

/// What reached the station of the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StationEvent {
    /// The store holds credentials, at the start or after a host kept new ones.
    Kept,
    /// The store holds no credentials after a host made it forget them.
    Forgotten,
    /// The radio joined the network of the last join.
    Joined,
    /// The radio failed to join the network of the last join.
    Failed,
    /// The joined link dropped.
    Lost,
    /// The wait that the station asked for ended.
    Waited,
    /// The network gave the time, and the clock took it.
    Synchronized,
    /// The network gave no time for the last ask for the clock.
    Unsynchronized,
}

/// What the runtime does for the station after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StationAsk {
    /// Join the network of the kept credentials in place of the network before.
    Join,
    /// Leave the network and join none.
    Leave,
    /// Wait this many microseconds and then report [`StationEvent::Waited`].
    Wait(u64),
    /// Synchronize the clock over the joined network and then report [`StationEvent::Synchronized`] or [`StationEvent::Unsynchronized`].
    Synchronize,
}

/// The link of the station to the network of the kept credentials.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Station {
    /// The store holds no credentials, so the radio joins no network.
    Unset,
    /// The radio joins the network after this many failed joins in a row.
    Joining { failures: u16 },
    /// The station waits before its next join after this many failed joins in a row.
    Waiting { failures: u16 },
    /// The radio joined the network, so the link counts as up, after this many failed synchronizations in a row.
    Up { failures: u16 },
}

impl Station {
    /// Takes one event and returns the next state with what the runtime has to do.
    ///
    /// Kept credentials join at once from every state, and a forget leaves the network from every state but [`Station::Unset`].
    /// A failed join waits for [`wait_after`] its count of failures in a row, and the end of that wait joins again.
    /// A joined link asks for the clock at once, and a lost link joins again at once with no failure counted.
    /// A synchronization that gave the time waits [`SYNCHRONIZED_WAIT_US`], and a failed one waits for [`wait_after`] its count of failed synchronizations in a row.
    /// The end of either wait asks for the clock again.
    /// A report that the state no longer awaits changes nothing, so a late report of the radio or of the clock moves no link.
    #[must_use]
    pub const fn take(self, event: StationEvent) -> (Self, Option<StationAsk>) {
        match (self, event) {
            (_, StationEvent::Kept) | (Self::Up { .. }, StationEvent::Lost) => {
                (Self::Joining { failures: 0 }, Some(StationAsk::Join))
            }
            (Self::Unset, StationEvent::Forgotten) => (Self::Unset, None),
            (
                Self::Joining { .. } | Self::Waiting { .. } | Self::Up { .. },
                StationEvent::Forgotten,
            ) => (Self::Unset, Some(StationAsk::Leave)),
            (Self::Joining { .. }, StationEvent::Joined) => {
                (Self::Up { failures: 0 }, Some(StationAsk::Synchronize))
            }
            (Self::Up { .. }, StationEvent::Synchronized) => (
                Self::Up { failures: 0 },
                Some(StationAsk::Wait(SYNCHRONIZED_WAIT_US)),
            ),
            (Self::Up { failures }, StationEvent::Unsynchronized) => {
                let failures = failures.saturating_add(1);
                (
                    Self::Up { failures },
                    Some(StationAsk::Wait(wait_after(failures))),
                )
            }
            (Self::Up { failures }, StationEvent::Waited) => {
                (Self::Up { failures }, Some(StationAsk::Synchronize))
            }
            (Self::Joining { failures }, StationEvent::Failed) => {
                let failures = failures.saturating_add(1);
                (
                    Self::Waiting { failures },
                    Some(StationAsk::Wait(wait_after(failures))),
                )
            }
            (Self::Waiting { failures }, StationEvent::Waited) => {
                (Self::Joining { failures }, Some(StationAsk::Join))
            }
            (
                Self::Unset,
                StationEvent::Joined
                | StationEvent::Failed
                | StationEvent::Lost
                | StationEvent::Waited
                | StationEvent::Synchronized
                | StationEvent::Unsynchronized,
            )
            | (
                Self::Joining { .. },
                StationEvent::Lost
                | StationEvent::Waited
                | StationEvent::Synchronized
                | StationEvent::Unsynchronized,
            )
            | (
                Self::Waiting { .. },
                StationEvent::Joined
                | StationEvent::Failed
                | StationEvent::Lost
                | StationEvent::Synchronized
                | StationEvent::Unsynchronized,
            )
            | (Self::Up { .. }, StationEvent::Joined | StationEvent::Failed) => (self, None),
        }
    }
}

/// The wait after a count of failed joins or failed synchronizations in a row.
///
/// The first failure waits [`FIRST_WAIT_US`], each later one doubles the wait, and no wait passes [`LONGEST_WAIT_US`].
#[must_use]
pub const fn wait_after(failures: u16) -> u64 {
    // Sixteen doublings pass the longest wait and keep the product far inside a `u64`.
    let doublings = if failures > 17 {
        16
    } else {
        failures.saturating_sub(1)
    };
    let wait = FIRST_WAIT_US.saturating_mul(1 << doublings);
    if wait > LONGEST_WAIT_US {
        LONGEST_WAIT_US
    } else {
        wait
    }
}

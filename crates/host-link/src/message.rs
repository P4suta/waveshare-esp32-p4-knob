//! The messages of the link, each with the format byte, a kind byte, and the fields of its kind in little-endian order.

use crate::Room;
use core::fmt;

/// The layout that this code writes and reads, which starts every message.
pub const FORMAT: u8 = 1;
/// The longest profile record that a message carries.
pub const RECORD_LIMIT: usize = 2048;
/// The longest credentials record that a message carries.
pub const CREDENTIALS_LIMIT: usize = 128;
/// The longest firmware name in a greeting.
pub const FIRMWARE_LIMIT: usize = 32;
/// The length of the longest message.
pub const PAYLOAD_CAPACITY: usize = 3 + RECORD_LIMIT;
/// The longest chunk of an app image, which fills the longest message after the format, the kind, and the four bytes of the offset.
pub const CHUNK_LIMIT: usize = PAYLOAD_CAPACITY - 6;

/// The bytes of one chunk of an app image, from 1 to [`CHUNK_LIMIT`] of them.
///
/// The debug form shows the length alone, because a chunk holds up to thousands of bytes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ImageChunk<'a>(&'a [u8]);

impl<'a> ImageChunk<'a> {
    #[must_use]
    pub const fn new(bytes: &'a [u8]) -> Option<Self> {
        if bytes.is_empty() || bytes.len() > CHUNK_LIMIT {
            None
        } else {
            Some(Self(bytes))
        }
    }

    #[must_use]
    pub const fn bytes(self) -> &'a [u8] {
        self.0
    }
}

impl fmt::Debug for ImageChunk<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ImageChunk")
            .field("length", &self.0.len())
            .finish_non_exhaustive()
    }
}

/// One of the profile slots of the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot(u8);

impl Slot {
    /// The number of profile slots.
    pub const COUNT: u8 = 4;
    pub const FIRST: Self = Self(0);

    #[must_use]
    pub const fn new(index: u8) -> Option<Self> {
        if index < Self::COUNT {
            Some(Self(index))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn index(self) -> u8 {
        self.0
    }
}

/// Which slots hold a profile, in slot order.
pub type Filled = [bool; Slot::COUNT as usize];

/// An output volume from 0 to 100, where 100 is the full volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Level(u8);

impl Level {
    pub const SILENT: Self = Self(0);
    pub const FULL: Self = Self(100);

    #[must_use]
    pub const fn new(percent: u8) -> Option<Self> {
        if percent <= Self::FULL.0 {
            Some(Self(percent))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn percent(self) -> u8 {
        self.0
    }
}

/// A local offset from universal time in minutes, from 12 hours behind to 14 hours ahead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Offset(i16);

impl Offset {
    pub const UTC: Self = Self(0);
    const EARLIEST: i16 = -12 * 60;
    const LATEST: i16 = 14 * 60;

    #[must_use]
    pub const fn new(minutes: i16) -> Option<Self> {
        if minutes >= Self::EARLIEST && minutes <= Self::LATEST {
            Some(Self(minutes))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn minutes(self) -> i16 {
        self.0
    }
}

/// The bytes of a credentials record, at most [`CREDENTIALS_LIMIT`] of them, which hold a passphrase as given.
///
/// The link carries every length up to the limit, so the decoder of the core judges an empty record too.
/// The debug form shows the length alone.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CredentialsRecord<'a>(&'a [u8]);

impl<'a> CredentialsRecord<'a> {
    #[must_use]
    pub const fn new(bytes: &'a [u8]) -> Option<Self> {
        if bytes.len() <= CREDENTIALS_LIMIT {
            Some(Self(bytes))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn bytes(self) -> &'a [u8] {
        self.0
    }
}

impl fmt::Debug for CredentialsRecord<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CredentialsRecord")
            .field("length", &self.0.len())
            .finish_non_exhaustive()
    }
}

/// What a message carries, which its second byte names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Hello,
    Select,
    Write,
    Read,
    Volume,
    Time,
    Credentials,
    Forget,
    Update,
    Chunk,
    Finish,
    Welcome,
    Record,
    Action,
    Written,
    Refused,
    Kept,
    Forgotten,
    Opened,
    Taken,
    Updated,
}

impl Kind {
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Hello => 0x01,
            Self::Select => 0x02,
            Self::Write => 0x03,
            Self::Read => 0x04,
            Self::Volume => 0x05,
            Self::Time => 0x06,
            Self::Credentials => 0x07,
            Self::Forget => 0x08,
            Self::Update => 0x09,
            Self::Chunk => 0x0A,
            Self::Finish => 0x0B,
            Self::Welcome => 0x81,
            Self::Record => 0x82,
            Self::Action => 0x83,
            Self::Written => 0x84,
            Self::Refused => 0x85,
            Self::Kept => 0x86,
            Self::Forgotten => 0x87,
            Self::Opened => 0x88,
            Self::Taken => 0x89,
            Self::Updated => 0x8A,
        }
    }

    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0x01 => Self::Hello,
            0x02 => Self::Select,
            0x03 => Self::Write,
            0x04 => Self::Read,
            0x05 => Self::Volume,
            0x06 => Self::Time,
            0x07 => Self::Credentials,
            0x08 => Self::Forget,
            0x09 => Self::Update,
            0x0A => Self::Chunk,
            0x0B => Self::Finish,
            0x81 => Self::Welcome,
            0x82 => Self::Record,
            0x83 => Self::Action,
            0x84 => Self::Written,
            0x85 => Self::Refused,
            0x86 => Self::Kept,
            0x87 => Self::Forgotten,
            0x88 => Self::Opened,
            0x89 => Self::Taken,
            0x8A => Self::Updated,
            _ => return None,
        })
    }
}

/// Why the device refused a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// The message names another format of the link.
    Format,
    /// The slot holds no profile.
    Slot,
    /// The record fails the profile decoder or the credentials decoder of the core.
    Record,
    /// The store failed to take the record or to forget the credentials, or the update slot failed to open, take, or finish the image.
    Store,
    /// The device takes no message of that kind from a host.
    Unexpected,
    /// The first chunk fails the update check of the core for the revision of the chip.
    Image,
    /// The chunk starts elsewhere than where the image so far ends.
    Order,
    /// The image can't hold the bytes that the check reads, the chunk ends past the length of the update, or the finish comes before that length.
    Length,
    /// No update is open.
    Closed,
}

impl Refusal {
    const fn code(self) -> u8 {
        match self {
            Self::Format => 1,
            Self::Slot => 2,
            Self::Record => 3,
            Self::Store => 4,
            Self::Unexpected => 5,
            Self::Image => 6,
            Self::Order => 7,
            Self::Length => 8,
            Self::Closed => 9,
        }
    }

    const fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            1 => Self::Format,
            2 => Self::Slot,
            3 => Self::Record,
            4 => Self::Store,
            5 => Self::Unexpected,
            6 => Self::Image,
            7 => Self::Order,
            8 => Self::Length,
            9 => Self::Closed,
            _ => return None,
        })
    }
}

/// One message of the link, which borrows its variable fields from the payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message<'a> {
    /// A host opens the link.
    Hello,
    /// A host selects the profile in a slot without a write.
    Select { slot: Slot },
    /// A host writes a profile record into a slot.
    Write { slot: Slot, record: &'a [u8] },
    /// A host asks for the profile record in a slot.
    Read { slot: Slot },
    /// A host shows its output volume and whether it mutes its output.
    Volume { level: Level, muted: bool },
    /// A host sets the clock to seconds since the Unix epoch and a local offset.
    Time { seconds: u64, offset: Offset },
    /// A host hands the device the credentials record of one Wi-Fi network.
    Credentials { record: CredentialsRecord<'a> },
    /// A host asks the device to forget the credentials that it keeps.
    Forget,
    /// A host opens an update of the firmware with an app image of this many bytes, in place of an update that was open.
    Update { length: u32 },
    /// A host sends the bytes of the image that start at this offset.
    Chunk { offset: u32, bytes: ImageChunk<'a> },
    /// A host ends the image, so the device finishes the update and starts the image.
    Finish,
    /// The device answers a greeting with its active slot, its filled slots, and its firmware name.
    Welcome {
        active: Slot,
        filled: Filled,
        firmware: &'a [u8],
    },
    /// The device sends the profile record in a slot.
    Record { slot: Slot, record: &'a [u8] },
    /// The device asks the host to run the command that the host maps to this number.
    Action { id: u16 },
    /// The device stored a profile record and starts again.
    Written { slot: Slot },
    /// The device refused a message of a kind.
    Refused { kind: Kind, reason: Refusal },
    /// The device keeps the credentials of the record in place of the ones before.
    Kept,
    /// The device keeps no credentials.
    Forgotten,
    /// The device opened the update, so the first chunk starts at offset zero.
    Opened,
    /// The device wrote a chunk, and the image holds this many bytes.
    Taken { end: u32 },
    /// The device took the whole image and starts it.
    Updated,
}

/// Why a payload holds no message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageFault {
    /// The payload has no format and kind.
    Empty,
    /// The payload names another format.
    Format(u8),
    /// The second byte of the payload names no kind that this format holds.
    Kind(u8),
    /// The payload of a kind has another length than its layout.
    Length { kind: u8 },
    /// A field of a kind holds a value outside its range.
    Field { kind: u8 },
}

/// Writes the fields of a message one after another.
struct Writer<'o> {
    out: &'o mut [u8],
    at: usize,
}

impl Writer<'_> {
    fn bytes(&mut self, bytes: &[u8]) -> Result<(), Room> {
        let end = self.at.checked_add(bytes.len()).ok_or(Room)?;
        self.out
            .get_mut(self.at..end)
            .ok_or(Room)?
            .copy_from_slice(bytes);
        self.at = end;
        Ok(())
    }

    fn byte(&mut self, byte: u8) -> Result<(), Room> {
        self.bytes(&[byte])
    }
}

impl Message<'_> {
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Hello => Kind::Hello,
            Self::Select { .. } => Kind::Select,
            Self::Write { .. } => Kind::Write,
            Self::Read { .. } => Kind::Read,
            Self::Volume { .. } => Kind::Volume,
            Self::Time { .. } => Kind::Time,
            Self::Credentials { .. } => Kind::Credentials,
            Self::Forget => Kind::Forget,
            Self::Welcome { .. } => Kind::Welcome,
            Self::Record { .. } => Kind::Record,
            Self::Action { .. } => Kind::Action,
            Self::Written { .. } => Kind::Written,
            Self::Refused { .. } => Kind::Refused,
            Self::Kept => Kind::Kept,
            Self::Forgotten => Kind::Forgotten,
            Self::Update { .. } => Kind::Update,
            Self::Chunk { .. } => Kind::Chunk,
            Self::Finish => Kind::Finish,
            Self::Opened => Kind::Opened,
            Self::Taken { .. } => Kind::Taken,
            Self::Updated => Kind::Updated,
        }
    }

    /// Writes the message and returns its length.
    ///
    /// # Errors
    ///
    /// Returns [`Room`] when the output is shorter than the message, and for a record or a firmware name that its layout can't hold.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, Room> {
        let mut writer = Writer { out, at: 0 };
        writer.byte(FORMAT)?;
        writer.byte(self.kind().code())?;
        match *self {
            Self::Hello
            | Self::Forget
            | Self::Kept
            | Self::Forgotten
            | Self::Finish
            | Self::Opened
            | Self::Updated => {}
            Self::Credentials { record } => writer.bytes(record.0)?,
            Self::Update { length } | Self::Taken { end: length } => {
                writer.bytes(&length.to_le_bytes())?;
            }
            Self::Chunk { offset, bytes } => {
                writer.bytes(&offset.to_le_bytes())?;
                writer.bytes(bytes.0)?;
            }
            Self::Select { slot } | Self::Read { slot } | Self::Written { slot } => {
                writer.byte(slot.0)?;
            }
            Self::Write { slot, record } | Self::Record { slot, record } => {
                if record.is_empty() || record.len() > RECORD_LIMIT {
                    return Err(Room);
                }
                writer.byte(slot.0)?;
                writer.bytes(record)?;
            }
            Self::Volume { level, muted } => {
                writer.byte(level.0)?;
                writer.byte(u8::from(muted))?;
            }
            Self::Time { seconds, offset } => {
                writer.bytes(&seconds.to_le_bytes())?;
                writer.bytes(&offset.0.to_le_bytes())?;
            }
            Self::Welcome {
                active,
                filled,
                firmware,
            } => {
                if firmware.len() > FIRMWARE_LIMIT {
                    return Err(Room);
                }
                writer.byte(active.0)?;
                writer.byte(mask(filled))?;
                writer.bytes(firmware)?;
            }
            Self::Action { id } => writer.bytes(&id.to_le_bytes())?,
            Self::Refused { kind, reason } => {
                writer.byte(kind.code())?;
                writer.byte(reason.code())?;
            }
        }
        Ok(writer.at)
    }
}

fn mask(filled: Filled) -> u8 {
    filled
        .iter()
        .rev()
        .fold(0, |mask, &full| (mask << 1) | u8::from(full))
}

fn unmask(mask: u8) -> Option<Filled> {
    if mask >> Slot::COUNT != 0 {
        return None;
    }
    let mut filled = [false; Slot::COUNT as usize];
    for (index, full) in filled.iter_mut().enumerate() {
        *full = mask >> index & 1 == 1;
    }
    Some(filled)
}

/// Reads one message from a payload.
///
/// # Errors
///
/// Returns a fault for another format, an unknown kind, a length outside the layout of the kind, and a field outside its range.
pub fn decode(payload: &[u8]) -> Result<Message<'_>, MessageFault> {
    let [format, code, fields @ ..] = payload else {
        return Err(MessageFault::Empty);
    };
    if *format != FORMAT {
        return Err(MessageFault::Format(*format));
    }
    let kind = Kind::from_code(*code).ok_or(MessageFault::Kind(*code))?;
    let length = MessageFault::Length { kind: *code };
    let field = MessageFault::Field { kind: *code };
    let slot = |index: u8| Slot::new(index).ok_or(field);
    Ok(match (kind, fields) {
        (Kind::Hello, []) => Message::Hello,
        (Kind::Forget, []) => Message::Forget,
        (Kind::Kept, []) => Message::Kept,
        (Kind::Forgotten, []) => Message::Forgotten,
        (Kind::Finish, []) => Message::Finish,
        (Kind::Opened, []) => Message::Opened,
        (Kind::Updated, []) => Message::Updated,
        (Kind::Update, [l0, l1, l2, l3]) => Message::Update {
            length: u32::from_le_bytes([*l0, *l1, *l2, *l3]),
        },
        (Kind::Taken, [e0, e1, e2, e3]) => Message::Taken {
            end: u32::from_le_bytes([*e0, *e1, *e2, *e3]),
        },
        (Kind::Chunk, [o0, o1, o2, o3, bytes @ ..]) => Message::Chunk {
            offset: u32::from_le_bytes([*o0, *o1, *o2, *o3]),
            bytes: ImageChunk::new(bytes).ok_or(length)?,
        },
        (Kind::Credentials, record) => Message::Credentials {
            record: CredentialsRecord::new(record).ok_or(length)?,
        },
        (Kind::Select, [index]) => Message::Select {
            slot: slot(*index)?,
        },
        (Kind::Read, [index]) => Message::Read {
            slot: slot(*index)?,
        },
        (Kind::Written, [index]) => Message::Written {
            slot: slot(*index)?,
        },
        (Kind::Write | Kind::Record, [index, record @ ..]) => {
            if record.is_empty() || record.len() > RECORD_LIMIT {
                return Err(length);
            }
            let slot = slot(*index)?;
            if kind == Kind::Write {
                Message::Write { slot, record }
            } else {
                Message::Record { slot, record }
            }
        }
        (Kind::Volume, [level, muted]) => Message::Volume {
            level: Level::new(*level).ok_or(field)?,
            muted: match muted {
                0 => false,
                1 => true,
                _ => return Err(field),
            },
        },
        (Kind::Time, [s0, s1, s2, s3, s4, s5, s6, s7, o0, o1]) => Message::Time {
            seconds: u64::from_le_bytes([*s0, *s1, *s2, *s3, *s4, *s5, *s6, *s7]),
            offset: Offset::new(i16::from_le_bytes([*o0, *o1])).ok_or(field)?,
        },
        (Kind::Welcome, [active, filled, firmware @ ..]) => {
            if firmware.len() > FIRMWARE_LIMIT {
                return Err(length);
            }
            Message::Welcome {
                active: slot(*active)?,
                filled: unmask(*filled).ok_or(field)?,
                firmware,
            }
        }
        (Kind::Action, [low, high]) => Message::Action {
            id: u16::from_le_bytes([*low, *high]),
        },
        (Kind::Refused, [refused, reason]) => Message::Refused {
            kind: Kind::from_code(*refused).ok_or(field)?,
            reason: Refusal::from_code(*reason).ok_or(field)?,
        },
        (
            Kind::Hello
            | Kind::Select
            | Kind::Read
            | Kind::Written
            | Kind::Write
            | Kind::Record
            | Kind::Volume
            | Kind::Time
            | Kind::Welcome
            | Kind::Action
            | Kind::Refused
            | Kind::Forget
            | Kind::Kept
            | Kind::Forgotten
            | Kind::Update
            | Kind::Chunk
            | Kind::Finish
            | Kind::Opened
            | Kind::Taken
            | Kind::Updated,
            _,
        ) => return Err(length),
    })
}

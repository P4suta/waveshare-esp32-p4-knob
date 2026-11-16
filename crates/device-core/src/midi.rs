/// A channel of Musical Instrument Digital Interface (MIDI) 1.0 from 1 through 16, which a status byte holds as 0 through 15.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Channel(u8);

impl Channel {
    /// The first channel, which a layer names unless it names another.
    pub const FIRST: Self = Self(0);

    #[must_use]
    pub const fn new(number: u8) -> Option<Self> {
        if number >= 1 && number <= 16 {
            Some(Self(number - 1))
        } else {
            None
        }
    }

    /// The number of the channel from 1 through 16.
    #[must_use]
    pub const fn number(self) -> u8 {
        self.0 + 1
    }
}

/// A data byte from 0 through 127.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Data(u8);

impl Data {
    #[must_use]
    pub const fn new(value: u8) -> Option<Self> {
        if value <= 127 {
            Some(Self(value))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }
}

/// A controller number from 0 through 119, below the channel mode messages at 120 through 127.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Controller(u8);

impl Controller {
    #[must_use]
    pub const fn new(number: u8) -> Option<Self> {
        if number <= 119 {
            Some(Self(number))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn number(self) -> u8 {
        self.0
    }
}

/// The velocity of a note-on from 1 through 127, so each note-on names a press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Velocity(u8);

impl Velocity {
    #[must_use]
    pub const fn new(value: u8) -> Option<Self> {
        if value >= 1 && value <= 127 {
            Some(Self(value))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }
}

/// How a relative control change carries the signed count of a knob step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// 1 through 63 for a step up and 127 down to 65 for a step down.
    TwosComplement,
    /// 64 plus the count.
    BinaryOffset,
    /// The count in the low six bits, with bit 6 set for a step down.
    SignedBit,
}

impl Encoding {
    pub const ALL: [Self; 3] = [Self::TwosComplement, Self::BinaryOffset, Self::SignedBit];
    /// The largest count that all three encodings carry.
    pub const MOST: u8 = 63;
    /// The largest count as the magnitude of a signed count.
    const CARRIED: u16 = Self::MOST as u16;

    /// The value of a signed count, clamped to [`Self::MOST`], or none for a count of zero.
    #[must_use]
    pub const fn value(self, count: i16) -> Option<Data> {
        let magnitude = match count.unsigned_abs() {
            0 => return None,
            carried @ 1..=Self::CARRIED => carried as u8,
            _ => Self::MOST,
        };
        let up = count.is_positive();
        Some(Data(match self {
            Self::TwosComplement if up => magnitude,
            Self::TwosComplement => 128 - magnitude,
            Self::BinaryOffset if up => 64 + magnitude,
            Self::BinaryOffset => 64 - magnitude,
            Self::SignedBit if up => magnitude,
            Self::SignedBit => 0x40 + magnitude,
        }))
    }
}

/// A message of MIDI 1.0 on one channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    NoteOn {
        channel: Channel,
        note: Data,
        velocity: Velocity,
    },
    /// A note-off with the release velocity 64, the middle of the data range.
    NoteOff {
        channel: Channel,
        note: Data,
    },
    ControlChange {
        channel: Channel,
        controller: Controller,
        value: Data,
    },
    ProgramChange {
        channel: Channel,
        program: Data,
    },
}

impl Message {
    /// The release velocity of each note-off.
    const RELEASE: u8 = 64;

    /// The bytes of the USB-MIDI event packet of the message on cable 0.
    ///
    /// The first byte holds the cable number over the code index number, and a zero follows the one data byte of a program change.
    #[must_use]
    pub const fn packet(self) -> [u8; 4] {
        match self {
            Self::NoteOn {
                channel,
                note,
                velocity,
            } => [0x09, 0x90 + channel.0, note.0, velocity.0],
            Self::NoteOff { channel, note } => [0x08, 0x80 + channel.0, note.0, Self::RELEASE],
            Self::ControlChange {
                channel,
                controller,
                value,
            } => [0x0B, 0xB0 + channel.0, controller.0, value.0],
            Self::ProgramChange { channel, program } => [0x0C, 0xC0 + channel.0, program.0, 0],
        }
    }
}

/// What a binding sends over MIDI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiAction {
    /// Each knob step sends the signed count of its strokes in the encoding.
    Relative {
        controller: Controller,
        encoding: Encoding,
    },
    /// A control change with a fixed value.
    Control {
        controller: Controller,
        value: Data,
    },
    /// A note-on and its note-off together.
    Note {
        note: Data,
        velocity: Velocity,
    },
    Program(Data),
}

/// The MIDI messages of one transition: one message, or the note-on and the note-off of one note, which travel together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Midi {
    One(Message),
    Pair(Message, Message),
}

/// The event packets of one transition, in the order of their messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packets {
    packets: [[u8; 4]; Packets::MOST],
    count: usize,
}

impl Packets {
    /// The most packets that one transition gives.
    pub const MOST: usize = 2;

    #[must_use]
    pub fn as_slice(&self) -> &[[u8; 4]] {
        self.packets.get(..self.count).unwrap_or(&[])
    }
}

impl Midi {
    #[must_use]
    pub const fn packets(self) -> Packets {
        match self {
            Self::One(message) => Packets {
                packets: [message.packet(), [0; 4]],
                count: 1,
            },
            Self::Pair(first, second) => Packets {
                packets: [first.packet(), second.packet()],
                count: 2,
            },
        }
    }
}

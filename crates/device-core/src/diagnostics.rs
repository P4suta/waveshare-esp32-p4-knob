//! The pages of answers that a device session reads, and the answers of the bus chips.

/// One page of answers on the diagnostics list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    /// The answers of the power manager, the motion sensor, and the real-time clock.
    Bus,
    /// The counters of the USB port.
    Usb,
    /// The answer of the card slot, which the page asks for when it opens.
    Card,
    /// The counters of the host link on the serial interface.
    Link,
    /// The profile of each slot and the slot in use.
    Profiles,
    /// The output path of the playback codec and the counters of the sounds, which the device list opens.
    Audio,
}

impl Sheet {
    /// The pages of the diagnostics list in its order, which holds five rows or fewer like every list.
    pub const LISTED: [Self; 5] = [Self::Bus, Self::Usb, Self::Card, Self::Link, Self::Profiles];
    /// Every page, with the pages of the diagnostics list first.
    pub const ALL: [Self; 6] = [
        Self::Bus,
        Self::Usb,
        Self::Card,
        Self::Link,
        Self::Profiles,
        Self::Audio,
    ];

    /// The name that the peripheral registry gives the page.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Bus => "bus",
            Self::Usb => "usb",
            Self::Card => "card",
            Self::Link => "link",
            Self::Profiles => "profiles",
            Self::Audio => "audio",
        }
    }
}

/// The counters of the host link since the start, which the serial task keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkCounters {
    /// The frames that the decoder completed.
    pub frames: u32,
    /// The frames whose message the serial task refused, and the frames that carried no payload.
    pub refused: u32,
    /// The times that the program left the serial interface.
    pub departures: u32,
}

impl LinkCounters {
    /// The counters at the start.
    pub const START: Self = Self {
        frames: 0,
        refused: 0,
        departures: 0,
    };
}

/// What the bus task made of the output path of the playback codec for one ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputPath {
    /// The path runs with the amplifier on.
    Running,
    /// The path stands still with the amplifier off.
    Stopped,
    /// The codec refused a step, so the amplifier is off and the next ask opens the codec again.
    Failed,
}

/// The output path as the audio task saw it last, and what became of each sound since the start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioCounters {
    /// The answer to the last ask for the path, or none before the first ask.
    pub path: Option<OutputPath>,
    /// The sounds whose every sample the stream took.
    pub sounds: u32,
    /// The sounds that found no running path after their ask.
    pub refused: u32,
    /// The sounds that lost samples to a stream that took none for a second.
    pub dropped: u32,
}

impl AudioCounters {
    /// The counters at the start.
    pub const START: Self = Self {
        path: None,
        sounds: 0,
        refused: 0,
        dropped: 0,
    };
}

/// What the card slot answered to a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAnswer {
    /// No card answered the bus.
    Silent,
    /// A card answered, and it holds no file system that the device reads.
    Unformatted,
    /// A card with a file system, with its size and its free space in bytes.
    Ready { size: u64, free: u64 },
}

/// The counters of the USB port since the start, and whether a host holds the link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsbCounters {
    pub ready: bool,
    /// The input reports that the host took.
    pub taken: u32,
    /// The input reports that the bus failed to deliver.
    pub failed: u32,
    /// The times that the host left or suspended the bus.
    pub downs: u32,
    /// The sets of instrument packets that found no host or no room.
    pub midi_dropped: u32,
}

impl UsbCounters {
    /// The counters before the core task read the port.
    pub const UNREAD: Self = Self {
        ready: false,
        taken: 0,
        failed: 0,
        downs: 0,
        midi_dropped: 0,
    };
}

/// What one bus chip answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer<T> {
    /// The bus task has asked nothing yet.
    Unread,
    /// The chip took no transfer.
    Silent,
    /// The identity register named another chip, with its byte.
    Foreign(u8),
    /// The values that the chip gave.
    Read(T),
}

/// The registers of the power manager that a reading takes, as the chip gave them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerRegisters {
    pub identity: u8,
    pub status_1: u8,
    pub status_2: u8,
    pub percent: u8,
}

/// The motion sensor with its identity, whether its setup held, and its last sample in counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionAnswer {
    pub identity: u8,
    pub set_up: bool,
    /// The last sample along X, Y, and Z, or none before the first sample.
    pub sample: Option<[i16; 3]>,
}

/// The real-time clock with the oscillator flag and the free byte of its last reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockAnswer {
    /// The oscillator stopped since the time was last set.
    pub stopped: bool,
    pub free_byte: u8,
}

/// The answers of the three bus chips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusAnswers {
    pub power: Answer<PowerRegisters>,
    pub motion: Answer<MotionAnswer>,
    pub clock: Answer<ClockAnswer>,
}

impl BusAnswers {
    /// The answers before the bus task asked any chip.
    pub const UNREAD: Self = Self {
        power: Answer::Unread,
        motion: Answer::Unread,
        clock: Answer::Unread,
    };
}

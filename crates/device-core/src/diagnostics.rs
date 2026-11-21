//! The pages of answers that a device session reads, and the answers of the bus chips.

use crate::{time::Micros, wifi::Station};

/// One page of answers, which the diagnostics list or the device list opens.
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
    /// The input path and the level of each microphone, which the device list opens.
    Microphones,
    /// The start and the counters of the program, which the device list opens.
    Program,
    /// The link to the network of the kept credentials and the last synchronization of the clock, which the wireless list opens.
    Wifi,
    /// The gauges that a host gives, which the tool list opens.
    Gauges,
}

impl Sheet {
    /// The pages of the diagnostics list in its order, which holds five rows or fewer like every list.
    pub const LISTED: [Self; 5] = [Self::Bus, Self::Usb, Self::Card, Self::Link, Self::Profiles];
    /// Every page, with the pages of the diagnostics list first.
    pub const ALL: [Self; 10] = [
        Self::Bus,
        Self::Usb,
        Self::Card,
        Self::Link,
        Self::Profiles,
        Self::Audio,
        Self::Microphones,
        Self::Program,
        Self::Wifi,
        Self::Gauges,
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
            Self::Microphones => "microphones",
            Self::Program => "program",
            Self::Wifi => "wifi",
            Self::Gauges => "gauges",
        }
    }
}

/// How the last synchronization of the clock over the network ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSync {
    /// No synchronization ended since the start.
    Unsynced,
    /// The network gave the time, and the clock took it.
    Synced,
    /// The network gave no time.
    Failed,
}

/// What the Wi-Fi page shows: the link of the station and the last synchronization of the clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WifiReading {
    pub station: Station,
    pub time: TimeSync,
}

impl WifiReading {
    /// The reading at the start, before the store gave any credentials.
    pub const START: Self = Self {
        station: Station::Unset,
        time: TimeSync::Unsynced,
    };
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

/// What the bus task made of a path of a codec for one ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecPath {
    /// The path runs with the amplifier on.
    Running,
    /// The path stands still with the amplifier off.
    Stopped,
    /// The codec refused a step, so the amplifier is off and the next ask opens the codec again.
    Failed,
}

/// The input path as the audio task saw it last, and the loudest sample of each microphone since the core task last took a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MicrophoneReading {
    /// The answer to the last ask for the input path, or none before the first ask.
    pub path: Option<CodecPath>,
    /// The size of the loudest sample of the left and the right microphone, or none without a frame.
    pub peaks: [Option<u16>; 2],
}

impl MicrophoneReading {
    /// The reading at the start.
    pub const START: Self = Self {
        path: None,
        peaks: [None; 2],
    };

    /// The reading with the loudest samples of more frames merged in.
    #[must_use]
    pub fn with_peaks(self, peaks: [u16; 2]) -> Self {
        let mut merged = self;
        for (kept, new) in merged.peaks.iter_mut().zip(peaks) {
            *kept = Some(kept.map_or(new, |old| old.max(new)));
        }
        merged
    }

    /// The reading without its peaks, so the next stretch starts unread.
    #[must_use]
    pub const fn without_peaks(self) -> Self {
        Self {
            path: self.path,
            peaks: [None; 2],
        }
    }
}

/// How loud the loudest sample of one microphone was over a stretch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeakLevel {
    /// No frame arrived.
    Unread,
    /// Every sample was zero.
    Silent,
    /// The loudest sample lay this many whole decibels below full scale, from 0 to 90.
    Below(u8),
}

/// The ratio of two sizes of a sample one decibel apart, ten to the power of minus one twentieth.
const DECIBEL_RATIO: f64 = 0.891_250_938_133_745_6;
/// The whole decibels below full scale of the smallest size of a sample, one.
const DEEPEST: u8 = 90;
/// The smallest size of a sample at each whole decibel below full scale from 0 to 89.
///
/// A size lies `d` whole decibels below full scale when it exceeds full scale times the ratio to the power `d + 1`.
const SMALLEST: [u16; DEEPEST as usize] = {
    let mut sizes = [0; DEEPEST as usize];
    let mut bound = 32_768.0;
    let mut below = 0;
    while below < sizes.len() {
        bound *= DECIBEL_RATIO;
        sizes[below] = bound as u16 + 1;
        below += 1;
    }
    sizes
};

impl PeakLevel {
    /// The level of the size of the loudest sample, or of a stretch without frames.
    #[must_use]
    pub const fn of(peak: Option<u16>) -> Self {
        let Some(size) = peak else {
            return Self::Unread;
        };
        if size == 0 {
            return Self::Silent;
        }
        let mut below = 0;
        let mut rest: &[u16] = &SMALLEST;
        while let [smallest, later @ ..] = rest {
            if size >= *smallest {
                return Self::Below(below);
            }
            below += 1;
            rest = later;
        }
        Self::Below(DEEPEST)
    }
}

/// The size of the loudest sample of each channel of the frames, or none without a frame.
#[must_use]
pub fn loudest(frames: &[[i16; 2]]) -> Option<[u16; 2]> {
    if frames.is_empty() {
        return None;
    }
    Some(frames.iter().fold([0, 0], |[left, right], [l, r]| {
        [left.max(l.unsigned_abs()), right.max(r.unsigned_abs())]
    }))
}

/// The parts of the program that start before the tasks, in the order of the program page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramStart {
    pub usb: bool,
    pub guard: bool,
    pub store: bool,
    pub stream: bool,
}

impl ProgramStart {
    /// A start in which every part came up.
    pub const STARTED: Self = Self {
        usb: true,
        guard: true,
        store: true,
        stream: true,
    };
}

/// The counters that the firmware keeps outside the tasks, as the program port gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramCounters {
    /// The reads of the sampler since the start, which wrap.
    pub reads: u32,
    /// The samples that found the queue of the core full.
    pub lost: u32,
    /// The times that the guard of the system timer put a counter back.
    pub repairs: u32,
    /// The fewest bytes that stayed free on the main stack so far, or none where the program can't tell.
    pub stack_free: Option<u32>,
}

/// What the program page shows: the start of each part and the counters of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramReading {
    /// The start of each part, or none before the core task read the port.
    pub start: Option<ProgramStart>,
    /// The reads of the sampler in a second, or none before two readings.
    pub read_rate: Option<u32>,
    pub lost: u32,
    pub repairs: u32,
    /// The times that the display task began a start of the panel.
    pub panel_starts: u32,
    pub stack_free: Option<u32>,
}

impl ProgramReading {
    /// The reading before the core task read the port.
    pub const UNREAD: Self = Self {
        start: None,
        read_rate: None,
        lost: 0,
        repairs: 0,
        panel_starts: 0,
        stack_free: None,
    };
}

/// One reading of a counter at an instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counted {
    pub at: Micros,
    pub count: u32,
}

/// The growth of a counter that wraps in a second between two readings, to the nearest whole count.
///
/// Readings at one instant or out of order give none.
#[must_use]
pub const fn per_second(earlier: Counted, later: Counted) -> Option<u32> {
    let Some(elapsed) = later.at.0.checked_sub(earlier.at.0) else {
        return None;
    };
    if elapsed == 0 {
        return None;
    }
    // A growth of at most 2^32 times a million stays far below the largest u64.
    let growth = later.count.wrapping_sub(earlier.count) as u64 * 1_000_000;
    let rate = growth.saturating_add(elapsed / 2) / elapsed;
    Some(if rate > u32::MAX as u64 {
        u32::MAX
    } else {
        rate as u32
    })
}

/// The output path as the audio task saw it last, and what became of each sound since the start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioCounters {
    /// The answer to the last ask for the path, or none before the first ask.
    pub path: Option<CodecPath>,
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
    /// The times that the host left, suspended, or configured the bus.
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

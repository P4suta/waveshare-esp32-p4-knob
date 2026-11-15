use std::fmt;

pub const TIMER_SLACK_MILLISECONDS: u64 = 100;

const FUSE_BYTES: usize = 1024;
const FUSE_VERSION_WORD: usize = 32;
const FUSE_WAFER_MAJOR: u32 = 3;
const FUSE_WAFER_MINOR: u32 = 1;
const FUSE_BLOCK_MINOR: u32 = 1;
const PREFIX: &str = "probe ";
const STARTED: &str = "started";
const FINISHED: &str = "finished";
const REJECTED_MAP: &str = "report map rejected";
const DISPLAY_CLOCK: &str = "display clock accepted";
const REPORT_PROTOCOL: u64 = 1;
const CRASH_MARKERS: [&str; 4] = [
    "Guru Meditation Error",
    "abort() was called",
    "assert failed:",
    "panicked at",
];
const BOOT_FAULT_TAGS: [&str; 4] = [
    ") boot: ",
    ") esp_image: ",
    ") flash_parts: ",
    ") boot_comm: ",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Input,
    Output,
}

impl Direction {
    fn from_report_type(value: u64) -> Option<Self> {
        match value {
            1 => Some(Self::Input),
            2 => Some(Self::Output),
            _ => None,
        }
    }
}

/// One report that the framework's parser serves in report protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub identifier: u8,
    pub direction: Direction,
    pub bytes: u16,
}

/// The keyboard input and output, consumer control, and pointer reports of the shared descriptor.
pub const REQUIRED_REPORTS: [Report; 4] = [
    Report {
        identifier: 1,
        direction: Direction::Input,
        bytes: 8,
    },
    Report {
        identifier: 1,
        direction: Direction::Output,
        bytes: 1,
    },
    Report {
        identifier: 2,
        direction: Direction::Input,
        bytes: 2,
    },
    Report {
        identifier: 3,
        direction: Direction::Input,
        bytes: 5,
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub cores: u8,
    pub revision: u16,
    pub elapsed_ms: u64,
    pub reports: Vec<Report>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeFault {
    Crashed(String),
    NeverStarted,
    NoChip,
    Revision { found: u16, lowest: u16 },
    NoTimer,
    Timer { requested_ms: u64, elapsed_ms: u64 },
    NoDisplayClock,
    ReportMapRejected,
    MissingReport(Report),
    Unfinished,
}

impl fmt::Display for ProbeFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Crashed(line) => write!(formatter, "program stopped with: {line}"),
            Self::NeverStarted => formatter.write_str("probe never started"),
            Self::NoChip => formatter.write_str("probe reported no chip identity"),
            Self::Revision { found, lowest } => write!(
                formatter,
                "chip revision {found} is older than the lowest accepted revision {lowest}"
            ),
            Self::NoTimer => formatter.write_str("probe reported no timer result"),
            Self::Timer {
                requested_ms,
                elapsed_ms,
            } => write!(
                formatter,
                "timer for {requested_ms} ms fired after {elapsed_ms} ms"
            ),
            Self::NoDisplayClock => {
                formatter.write_str("probe never reported an accepted display clock source")
            }
            Self::ReportMapRejected => {
                formatter.write_str("framework parser rejected the report descriptor")
            }
            Self::MissingReport(report) => write!(
                formatter,
                "framework parser found no {:?} report {} with {} bytes",
                report.direction, report.identifier, report.bytes
            ),
            Self::Unfinished => formatter.write_str("probe never finished"),
        }
    }
}

impl std::error::Error for ProbeFault {}

fn crash(line: &str) -> bool {
    CRASH_MARKERS.iter().any(|marker| line.contains(marker))
        || (line.starts_with("E (") && BOOT_FAULT_TAGS.iter().any(|tag| line.contains(tag)))
}

fn statements(transcript: &str) -> impl Iterator<Item = &str> {
    transcript
        .lines()
        .filter_map(|line| line.trim_end().strip_prefix(PREFIX))
}

fn field<T: std::str::FromStr>(statement: &str, key: &str) -> Option<T> {
    statement
        .split_whitespace()
        .filter_map(|token| token.split_once('='))
        .find(|(name, _)| *name == key)
        .and_then(|(_, value)| value.parse().ok())
}

fn report(statement: &str) -> Option<Report> {
    let fields = statement.strip_prefix("report ")?;
    if field::<u64>(fields, "protocol")? != REPORT_PROTOCOL {
        return None;
    }
    Some(Report {
        identifier: field(fields, "id")?,
        direction: Direction::from_report_type(field(fields, "type")?)?,
        bytes: field(fields, "bytes")?,
    })
}

/// Reports whether the transcript holds the finish statement or a crash, so the emulator can stop.
pub fn settled(transcript: &str) -> bool {
    transcript.lines().any(crash) || statements(transcript).any(|statement| statement == FINISHED)
}

/// Judges one emulator transcript of the probe program.
///
/// # Errors
///
/// Returns the first missing or wrong observation.
pub fn verdict(transcript: &str, lowest_revision: u16) -> Result<Observation, ProbeFault> {
    if let Some(line) = transcript.lines().find(|line| crash(line)) {
        return Err(ProbeFault::Crashed(line.trim_end().to_owned()));
    }
    if !statements(transcript).any(|statement| statement == STARTED) {
        return Err(ProbeFault::NeverStarted);
    }
    let (cores, revision) = statements(transcript)
        .filter_map(|statement| statement.strip_prefix("chip "))
        .find_map(|fields| Some((field(fields, "cores")?, field(fields, "revision")?)))
        .ok_or(ProbeFault::NoChip)?;
    if revision < lowest_revision {
        return Err(ProbeFault::Revision {
            found: revision,
            lowest: lowest_revision,
        });
    }
    let (requested_ms, elapsed_ms) = statements(transcript)
        .filter_map(|statement| statement.strip_prefix("timer "))
        .find_map(|fields| {
            Some((
                field::<u64>(fields, "requested_ms")?,
                field::<u64>(fields, "elapsed_ms")?,
            ))
        })
        .ok_or(ProbeFault::NoTimer)?;
    if !(requested_ms..=requested_ms.saturating_add(TIMER_SLACK_MILLISECONDS)).contains(&elapsed_ms)
    {
        return Err(ProbeFault::Timer {
            requested_ms,
            elapsed_ms,
        });
    }
    if !statements(transcript).any(|statement| statement == DISPLAY_CLOCK) {
        return Err(ProbeFault::NoDisplayClock);
    }
    if statements(transcript).any(|statement| statement == REJECTED_MAP) {
        return Err(ProbeFault::ReportMapRejected);
    }
    let reports: Vec<Report> = statements(transcript).filter_map(report).collect();
    if let Some(missing) = REQUIRED_REPORTS
        .iter()
        .find(|required| !reports.contains(required))
    {
        return Err(ProbeFault::MissingReport(*missing));
    }
    if !statements(transcript).any(|statement| statement == FINISHED) {
        return Err(ProbeFault::Unfinished);
    }
    Ok(Observation {
        cores,
        revision,
        elapsed_ms,
        reports,
    })
}

/// The fuse contents of a chip of revision 3.1 whose block version marks the converter as calibrated.
///
/// Without that block version, startup calibrates the analog converter itself, which the emulator doesn't model.
pub fn emulated_fuses() -> Vec<u8> {
    let word = FUSE_WAFER_MINOR
        | ((FUSE_WAFER_MAJOR & 0x3) << 4)
        | (FUSE_BLOCK_MINOR << 8)
        | ((FUSE_WAFER_MAJOR >> 2) << 23);
    let mut fuses = Vec::from([0_u8; FUSE_BYTES]);
    if let Some(target) = fuses.get_mut(FUSE_VERSION_WORD..FUSE_VERSION_WORD + 4) {
        target.copy_from_slice(&word.to_le_bytes());
    }
    fuses
}

/// Arguments that run the merged flash image on the emulated chip without a window.
pub fn emulator_arguments(image: &str, fuses: &str, transcript: &str) -> Vec<String> {
    Vec::from([
        "-machine".to_owned(),
        "esp32p4".to_owned(),
        "-display".to_owned(),
        "none".to_owned(),
        "-monitor".to_owned(),
        "none".to_owned(),
        "-serial".to_owned(),
        format!("file:{transcript}"),
        "-drive".to_owned(),
        format!("file={image},if=mtd,format=raw"),
        "-drive".to_owned(),
        format!("file={fuses},if=none,format=raw,id=efuse"),
        "-global".to_owned(),
        "driver=nvram.esp32p4.efuse,property=drive,value=efuse".to_owned(),
    ])
}

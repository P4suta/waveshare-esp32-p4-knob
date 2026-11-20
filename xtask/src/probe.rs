pub use device_core::hid::Direction;
use device_core::hid::LAYOUTS;
use std::fmt;

pub const TIMER_SLACK_MILLISECONDS: u64 = 100;

const FUSE_BYTES: usize = 1024;
const FUSE_VERSION_WORD: usize = 32;
const FUSE_WAFER_MAJOR: u32 = 3;
const FUSE_WAFER_MINOR: u32 = 1;
const FUSE_BLOCK_MINOR: u32 = 1;
const PREFIX: &str = "probe ";
const DEVICE_PREFIX: &str = "knob ";
const STARTED: &str = "started";
const FINISHED: &str = "finished";
const REJECTED_MAP: &str = "report map rejected";
const DISPLAY_CLOCK: &str = "display clock accepted";
/// The start of each statement about the start of the coprocessor.
const RADIO: &str = "radio ";
const RADIO_AGAIN: &str = "radio again ";
/// The start of the statement that the device program prints once after the outcome of its radio.
const LATER: &str = "later ";
/// The start of each statement about a check of the card slot.
const CARD: &str = "card answered ";
const CARD_AGAIN: &str = "card again answered ";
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

fn direction(report_type: u64) -> Option<Direction> {
    match report_type {
        1 => Some(Direction::Input),
        2 => Some(Direction::Output),
        _ => None,
    }
}

/// One report that the framework's parser serves in report protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub identifier: u8,
    pub direction: Direction,
    pub bytes: u16,
}

/// Every report that the core's descriptor declares, as the framework's parser has to find it.
pub fn required_reports() -> [Report; LAYOUTS.len()] {
    LAYOUTS.map(|layout| Report {
        identifier: layout.id as u8,
        direction: layout.direction,
        bytes: u16::try_from(layout.bytes).unwrap_or(u16::MAX),
    })
}

/// What the start of the coprocessor did on the emulated chip, which holds no coprocessor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RadioStart {
    Started,
    /// The start returned the error with these words.
    Failed(String),
    /// The start still waited when the probe stopped waiting for it.
    Waiting,
}

/// What a check of the card slot answered on the emulated chip, which holds no card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardCheck {
    Ready,
    Unformatted,
    Silent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub cores: u8,
    pub revision: u16,
    pub elapsed_ms: u64,
    pub reports: Vec<Report>,
    pub radio: RadioStart,
    /// The outcome of a second start after the first, which a retry of the radio meets.
    pub radio_again: RadioStart,
    /// The answer of a check of the card slot between the two starts.
    pub card: CardCheck,
    /// The answer of a second check of the card slot after the second start.
    pub card_again: CardCheck,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeFault {
    Crashed(String),
    NeverStarted,
    NoChip,
    Revision {
        found: u16,
        lowest: u16,
    },
    NoTimer,
    Timer {
        requested_ms: u64,
        elapsed_ms: u64,
    },
    NoDisplayClock,
    ReportMapRejected,
    MissingReport(Report),
    NoRadioOutcome,
    NoSecondRadioOutcome,
    /// A retry after a failed start met another outcome, so the failed start or the card check between kept what it took.
    Retry {
        first: RadioStart,
        again: RadioStart,
    },
    NoCardOutcome,
    NoSecondCardOutcome,
    /// A card check after a failed start of the coprocessor met another answer, so the failed start took the card host from the card slot.
    CardRetry {
        first: CardCheck,
        again: CardCheck,
    },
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
            Self::NoRadioOutcome => {
                formatter.write_str("probe reported no outcome of the start of the coprocessor")
            }
            Self::NoSecondRadioOutcome => formatter
                .write_str("probe reported no outcome of a second start of the coprocessor"),
            Self::Retry { first, again } => write!(
                formatter,
                "a retry of the coprocessor met {again:?} after a first start that met {first:?}"
            ),
            Self::NoCardOutcome => {
                formatter.write_str("probe reported no answer of the card check between the starts")
            }
            Self::NoSecondCardOutcome => formatter
                .write_str("probe reported no answer of the card check after the second start"),
            Self::CardRetry { first, again } => write!(
                formatter,
                "a card check after a failed start of the coprocessor met {again:?} after a check that met {first:?}"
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

/// The first outcome of a start of the coprocessor under a prefix of the probe statements.
fn radio_outcome(transcript: &str, prefix: &str) -> Option<RadioStart> {
    statements(transcript)
        .filter_map(|statement| statement.strip_prefix(prefix))
        .find_map(|outcome| match outcome {
            "started" => Some(RadioStart::Started),
            "waiting" => Some(RadioStart::Waiting),
            failed => failed
                .strip_prefix("failed: ")
                .map(|error| RadioStart::Failed(error.to_owned())),
        })
}

/// The first answer of a check of the card slot under a prefix of the probe statements.
fn card_outcome(transcript: &str, prefix: &str) -> Option<CardCheck> {
    statements(transcript)
        .filter_map(|statement| statement.strip_prefix(prefix))
        .find_map(|answer| match answer {
            "ready" => Some(CardCheck::Ready),
            "unformatted" => Some(CardCheck::Unformatted),
            "silent" => Some(CardCheck::Silent),
            _ => None,
        })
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
        direction: direction(field(fields, "type")?)?,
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
    if let Some(missing) = required_reports()
        .into_iter()
        .find(|required| !reports.contains(required))
    {
        return Err(ProbeFault::MissingReport(missing));
    }
    let radio = radio_outcome(transcript, RADIO).ok_or(ProbeFault::NoRadioOutcome)?;
    let card = card_outcome(transcript, CARD).ok_or(ProbeFault::NoCardOutcome)?;
    let radio_again =
        radio_outcome(transcript, RADIO_AGAIN).ok_or(ProbeFault::NoSecondRadioOutcome)?;
    let card_again = card_outcome(transcript, CARD_AGAIN).ok_or(ProbeFault::NoSecondCardOutcome)?;
    if matches!(radio, RadioStart::Failed(_)) && radio_again != radio {
        return Err(ProbeFault::Retry {
            first: radio,
            again: radio_again,
        });
    }
    if matches!(radio_again, RadioStart::Failed(_)) && card_again != card {
        return Err(ProbeFault::CardRetry {
            first: card,
            again: card_again,
        });
    }
    if !statements(transcript).any(|statement| statement == FINISHED) {
        return Err(ProbeFault::Unfinished);
    }
    Ok(Observation {
        cores,
        revision,
        elapsed_ms,
        reports,
        radio,
        radio_again,
        card,
        card_again,
    })
}

/// What the device program printed on the emulated chip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceObservation {
    /// The size of the future of the device tasks.
    pub future_bytes: u32,
    /// The sampler reads that the last status statement counts.
    pub reads: u32,
    /// The waits of the tasks that the last status statement counts.
    pub waits: u32,
    /// The fewest free bytes of the main stack since the start, as the last status statement reports them.
    pub main_stack_free: u32,
    pub boot_key_high: bool,
    pub power_key_high: bool,
    /// Whether the USB port started, which the emulated chip lacks.
    pub usb_started: bool,
    /// Whether the guard of the system timer started, which a spin of the motor needs.
    pub guard_started: bool,
    /// Whether the settings store opened its partition.
    pub store_opened: bool,
    /// What the start of the radio did, which a status statement after it shows the program survive.
    pub radio: RadioStart,
    /// The slot state of the running image before the program confirmed it.
    pub image: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceFault {
    Crashed(String),
    NeverStarted,
    /// The stream didn't start both channels, so its driver refused the format or the wires of the board.
    NoStream,
    NoFuture,
    Future {
        bytes: u32,
        bound: u32,
    },
    FewStatuses {
        seen: usize,
    },
    ReadsStandStill {
        earlier: u32,
        later: u32,
    },
    WaitsStandStill {
        first: u32,
        last: u32,
    },
    /// The console gave no reply that starts with these words.
    NoConsoleReply(&'static str),
    /// A line of the transcript shows the passphrase that the probe typed.
    ConsoleEcho,
    /// The program stated no outcome of the start of the radio.
    NoRadioOutcome,
    /// No status statement after the outcome of the radio shows a wait count that grew, so the tasks stopped.
    NoStatusAfterRadio,
    /// The program stated no slot state of its image and no outcome of its confirmation.
    NoImageState,
}

impl fmt::Display for DeviceFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Crashed(line) => write!(formatter, "program stopped with: {line}"),
            Self::NeverStarted => formatter.write_str("device program never started"),
            Self::NoStream => formatter.write_str(
                "the stream never started both channels, so its driver refused the format or the wires",
            ),
            Self::NoFuture => formatter.write_str("device program reported no future size"),
            Self::Future { bytes, bound } => write!(
                formatter,
                "the future of the device tasks takes {bytes} bytes, and its bound is {bound}"
            ),
            Self::FewStatuses { seen } => write!(
                formatter,
                "device program printed {seen} of {DEVICE_STATUSES} status statements"
            ),
            Self::ReadsStandStill { earlier, later } => write!(
                formatter,
                "the sampler read count went from {earlier} to {later}"
            ),
            Self::WaitsStandStill { first, last } => write!(
                formatter,
                "the count of waits went from {first} to {last}, so the tasks stand still"
            ),
            Self::NoConsoleReply(reply) => {
                write!(formatter, "the console gave no reply that starts with {reply:?}")
            }
            Self::ConsoleEcho => {
                formatter.write_str("a line of the transcript shows the passphrase that the probe typed")
            }
            Self::NoRadioOutcome => {
                formatter.write_str("device program stated no outcome of the start of the radio")
            }
            Self::NoStatusAfterRadio => formatter.write_str(
                "no status after the outcome of the radio shows a wait count that grew",
            ),
            Self::NoImageState => formatter.write_str(
                "device program stated no slot state of its image and no outcome of its confirmation",
            ),
        }
    }
}

impl std::error::Error for DeviceFault {}

/// The status statements that the device program prints after its start.
pub const DEVICE_STATUSES: usize = 3;

/// The passphrase that the probe types on the console, which no line of the transcript may show.
pub const CONSOLE_PASSPHRASE: &str = "correct horse battery";
/// The lines that the probe types on the console of the device program, each after the statement that starts with its marker.
pub const CONSOLE_TYPING: [(&str, &str); 3] = [
    (
        "knob status ",
        "wifi join emulated-net\tcorrect horse battery",
    ),
    ("console wifi kept ", "wifi status"),
    ("console wifi state=", "wifi forget"),
];
/// The starts of the replies that the console of the device program has to give.
pub const CONSOLE_REPLIES: [&str; 3] = [
    "console wifi kept name=12 passphrase=21",
    "console wifi state=",
    "console wifi forgot",
];

/// The next line to type on the console, once the transcript holds the marker of that line.
#[must_use]
pub fn console_typing_due(transcript: &str, typed: usize) -> Option<&'static str> {
    let (marker, line) = CONSOLE_TYPING.get(typed)?;
    transcript
        .lines()
        .any(|statement| statement.trim_end().starts_with(marker))
        .then_some(*line)
}

/// Reports whether the transcript holds every status statement or a crash, so the emulator can stop.
pub fn device_settled(transcript: &str) -> bool {
    let replied = CONSOLE_REPLIES
        .last()
        .is_some_and(|reply| replied(transcript, reply));
    transcript.lines().any(crash)
        || (statuses(transcript).count() >= DEVICE_STATUSES
            && replied
            && later_waits(transcript).is_some())
}

/// Whether a line of the transcript starts with a reply of the console.
fn replied(transcript: &str, reply: &str) -> bool {
    transcript
        .lines()
        .any(|line| line.trim_end().starts_with(reply))
}

fn device_statements(transcript: &str) -> impl Iterator<Item = &str> {
    transcript
        .lines()
        .filter_map(|line| line.trim_end().strip_prefix(DEVICE_PREFIX))
}

/// One status statement of the device program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Status {
    reads: u32,
    waits: u32,
    /// The fewest free bytes of the main stack since the start.
    main_stack_free: u32,
}

/// Each status statement that names every field.
fn statuses(transcript: &str) -> impl Iterator<Item = Status> {
    device_statements(transcript)
        .filter_map(|statement| statement.strip_prefix("status "))
        .filter_map(|fields| {
            Some(Status {
                reads: field(fields, "reads")?,
                waits: field(fields, "waits")?,
                main_stack_free: field(fields, "main_stack_free")?,
            })
        })
}

/// The outcome of the start of the radio of the device program, with the statements that follow it.
fn device_radio(transcript: &str) -> Option<(RadioStart, impl Iterator<Item = &str>)> {
    let mut statements = device_statements(transcript);
    let outcome =
        statements
            .by_ref()
            .find_map(|statement| match statement.strip_prefix(RADIO)? {
                "started" => Some(RadioStart::Started),
                failed => failed
                    .strip_prefix("failed: ")
                    .map(|error| RadioStart::Failed(error.to_owned())),
            })?;
    Some((outcome, statements))
}

/// The wait count of the first statement after the outcome of the radio, which the status thread prints once.
fn later_waits(transcript: &str) -> Option<u32> {
    let (_, mut after) = device_radio(transcript)?;
    after.find_map(|statement| field(statement.strip_prefix(LATER)?, "waits"))
}

/// Judges one emulator transcript of the device program.
///
/// # Errors
///
/// Returns the first missing or wrong observation.
pub fn device_verdict(
    transcript: &str,
    future_bound: u32,
) -> Result<DeviceObservation, DeviceFault> {
    if let Some(line) = transcript.lines().find(|line| crash(line)) {
        return Err(DeviceFault::Crashed(line.trim_end().to_owned()));
    }
    let (boot_key_high, power_key_high, usb_started, guard_started, store_opened, stream_started) =
        device_statements(transcript)
            .filter_map(|statement| statement.strip_prefix("started "))
            .find_map(|fields| {
                Some((
                    field(fields, "boot_key_high")?,
                    field(fields, "power_key_high")?,
                    field(fields, "usb")?,
                    field(fields, "guard")?,
                    field(fields, "store")?,
                    field::<bool>(fields, "stream")?,
                ))
            })
            .ok_or(DeviceFault::NeverStarted)?;
    if !stream_started {
        return Err(DeviceFault::NoStream);
    }
    let future_bytes = device_statements(transcript)
        .filter_map(|statement| statement.strip_prefix("future "))
        .find_map(|fields| field(fields, "bytes"))
        .ok_or(DeviceFault::NoFuture)?;
    if future_bytes > future_bound {
        return Err(DeviceFault::Future {
            bytes: future_bytes,
            bound: future_bound,
        });
    }
    let seen: Vec<Status> = statuses(transcript).take(DEVICE_STATUSES).collect();
    let (Some(first), Some(last), true) =
        (seen.first(), seen.last(), seen.len() == DEVICE_STATUSES)
    else {
        return Err(DeviceFault::FewStatuses { seen: seen.len() });
    };
    if let Some((earlier, later)) = seen
        .iter()
        .zip(seen.iter().skip(1))
        .find(|(earlier, later)| later.reads <= earlier.reads)
    {
        return Err(DeviceFault::ReadsStandStill {
            earlier: earlier.reads,
            later: later.reads,
        });
    }
    if last.waits <= first.waits {
        return Err(DeviceFault::WaitsStandStill {
            first: first.waits,
            last: last.waits,
        });
    }
    if let Some(reply) = CONSOLE_REPLIES
        .iter()
        .find(|reply| !replied(transcript, reply))
    {
        return Err(DeviceFault::NoConsoleReply(reply));
    }
    if transcript.contains(CONSOLE_PASSPHRASE) {
        return Err(DeviceFault::ConsoleEcho);
    }
    let (radio, _) = device_radio(transcript).ok_or(DeviceFault::NoRadioOutcome)?;
    if later_waits(transcript).is_none_or(|waits| waits <= last.waits) {
        return Err(DeviceFault::NoStatusAfterRadio);
    }
    let image = device_statements(transcript)
        .filter_map(|statement| statement.strip_prefix("image "))
        .find_map(|fields| {
            field::<String>(fields, "confirmed")?;
            field::<String>(fields, "state")
        })
        .ok_or(DeviceFault::NoImageState)?;
    Ok(DeviceObservation {
        future_bytes,
        reads: last.reads,
        waits: last.waits,
        main_stack_free: last.main_stack_free,
        boot_key_high,
        power_key_high,
        usb_started,
        guard_started,
        store_opened,
        radio,
        image,
    })
}

/// The last lines of the error stream of an emulator that a failed verdict names.
const ENDING_LINES: usize = 5;

/// Names how an emulator run ended, with the status of an emulator that ended on its own and the last lines of its error stream.
///
/// A verdict that fails names it, because an emulator that stops before the program prints names its cause there alone.
#[must_use]
pub fn emulator_ending(exit: Option<&str>, errors: &str) -> String {
    let how = exit.map_or_else(
        || "the emulator ran until the probe stopped it".to_owned(),
        |status| format!("the emulator ended with {status}"),
    );
    let lines: Vec<&str> = errors
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let last = lines
        .get(lines.len().saturating_sub(ENDING_LINES)..)
        .unwrap_or_default();
    if last.is_empty() {
        format!("{how}, and its error stream stayed empty")
    } else {
        format!(
            "{how}, and its error stream ended with: {}",
            last.join(" | ")
        )
    }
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
/// The arguments of a run whose serial port reads the standard input of the emulator and writes its standard output.
#[must_use]
pub fn console_emulator_arguments(image: &str, fuses: &str) -> Vec<String> {
    emulator_arguments(image, fuses, "")
        .into_iter()
        .map(|argument| {
            if argument == "file:" {
                "stdio".to_owned()
            } else {
                argument
            }
        })
        .collect()
}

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

use crate::{
    board::{Bench, Output, PowerManager, UpdateStep, WifiStep},
    script::{PowerInput, Step},
};
use device_core::{binding::Profile, hid::Report, wifi::Lengths};
use device_runtime::ports::Drive;
use sha2::{Digest, Sha256};
use std::{fmt, io};

/// How long a `tap` rests its finger, in microseconds.
const TAP_US: u64 = 60_000;

/// The word after the time in a line of a log, one for each output.
pub const OUTPUTS: [&str; 17] = [
    "amplifier",
    "brightness",
    "console",
    "credentials",
    "frame",
    "input",
    "midi",
    "motor",
    "pair",
    "pixels",
    "radio",
    "report",
    "sound",
    "store",
    "time",
    "update",
    "wifi",
];

/// The replay ended before the panel showed a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoFrame;

impl fmt::Display for NoFrame {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the replay ended before the panel showed a frame")
    }
}

impl std::error::Error for NoFrame {}

/// What the board gave to the outside during one replay.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Recording {
    lines: Vec<String>,
    frame: Option<Vec<u8>>,
}

impl Recording {
    /// The last frame that the panel showed, as the panel took it.
    ///
    /// # Errors
    ///
    /// Returns a fault when the panel showed no frame.
    pub fn frame(&self) -> Result<&[u8], NoFrame> {
        self.frame.as_deref().ok_or(NoFrame)
    }

    /// One line for each output in order, which starts with its time in microseconds.
    ///
    /// A `frame` line ends with the digest of the frame.
    /// A `motor` line ends with the drive that the motor took.
    /// An `amplifier` line ends with the state that the amplifier took.
    /// A `sound` line marks the first sample that entered the empty stream of the speaker, or the last one that left it.
    /// The line of the last sample ends with the count of the samples and their largest size.
    /// It adds the count of the samples that left while nothing reached the ear.
    /// A `report` line ends with the report identifier and the payload bytes that the host took.
    /// A `radio` line names the number of the radio host before the same words.
    /// A `pair` line names the number of the radio host whose bond the radio forgot.
    /// A `credentials` line names the octets of the network name and the characters of the passphrase, or `open`, of a kept record.
    /// It shows no byte of either, and it states each forget of the store.
    /// An `update` line names the length that an update opened, the count of the bytes that one write took, or the end of the update.
    /// An end shows as `finished` or `abandoned`, and `boots` marks the ask to start the finished image, which the simulator leaves unanswered.
    /// A `wifi` line names the octets of the network name and the characters of the passphrase, or `open`, of each join, and it states each leave.
    /// It shows no byte of either.
    /// A `time` line names the seconds since the Unix epoch that the time server gave, or `none`.
    #[must_use]
    pub fn log(&self) -> String {
        self.lines.iter().map(|line| format!("{line}\n")).collect()
    }
}

/// The report identifier and the payload bytes of a report that a host took.
fn taken_words(report: Report) -> String {
    let bytes: String = report
        .payload()
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("{} {bytes}", report.id() as u8)
}

/// The octets of the network name and the characters of the passphrase, or `open`, without a byte of either.
fn length_words(lengths: Lengths) -> String {
    let passphrase = lengths
        .passphrase
        .map_or_else(|| "open".to_owned(), |length| length.to_string());
    format!("{} {passphrase}", lengths.ssid)
}

/// The digest of a frame in lowercase hexadecimal digits.
#[must_use]
pub fn digest(frame: &[u8]) -> String {
    format!("{:x}", Sha256::digest(frame))
}

/// Plays one step of a script on the bench.
fn apply(bench: &mut Bench<'_>, step: Step) -> io::Result<()> {
    match step {
        Step::Wait { ms } => bench.advance_us(u64::from(ms) * 1_000),
        Step::Turn { turn, detents } => (0..detents).try_for_each(|_| bench.detent(turn)),
        Step::Press(key) => bench.press(key),
        Step::Link { up } => bench.link(up),
        Step::Touch(point) => {
            bench.finger(Some(point));
            Ok(())
        }
        Step::Lift => bench.lift(),
        Step::Tap(point) => {
            bench.rest(point, TAP_US)?;
            bench.lift()
        }
        Step::Swipe { from, to, ms } => bench.swipe(from, to, u64::from(ms) * 1_000),
        Step::Battery(input) => {
            let power = bench.power();
            match input {
                PowerInput::Connected { percent, charge } => power.state(
                    [PowerManager::CONNECTED, PowerManager::charger(charge)],
                    percent,
                ),
                PowerInput::Absent => power.state([0, 0], 0),
            }
            Ok(())
        }
        Step::Tilt => {
            bench.motion().tilt();
            Ok(())
        }
        Step::Voice { sizes } => {
            bench.voice(sizes);
            Ok(())
        }
        Step::Fail(part) => {
            bench.program().fail(part);
            Ok(())
        }
        Step::Lose { samples } => {
            bench.program().lose(samples);
            Ok(())
        }
        Step::Radio { up } => bench.radio(up),
        Step::Network { up } => bench.network(up),
        Step::Console(line) => bench.type_line(&line),
    }
}

/// What the bench gave to the outside since the last taking.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Taken {
    /// One log line for each output in order.
    pub lines: Vec<String>,
    /// The last frame among the outputs.
    pub frame: Option<Vec<u8>>,
}

/// Runs the production tasks under a profile and lends the bench to the caller for the length of the call.
///
/// # Errors
///
/// Returns an error when the tasks never go quiet or the caller returns one.
pub fn session<T>(
    profile: &Profile,
    body: impl FnOnce(&mut Bench<'_>) -> io::Result<T>,
) -> io::Result<T> {
    crate::bench!(_rig, bench, *profile);
    body(&mut bench)
}

/// Plays the steps of a script on the bench.
///
/// # Errors
///
/// Returns an error when the tasks never go quiet.
pub fn play(bench: &mut Bench<'_>, steps: &[Step]) -> io::Result<()> {
    steps.iter().try_for_each(|step| apply(bench, step.clone()))
}

/// Takes every output that the bench gathered since the last taking, with its frames.
///
/// # Errors
///
/// Returns an error when the bench holds no frame for a frame output.
pub fn take(bench: &mut Bench<'_>) -> io::Result<Taken> {
    let mut frames = bench.frames.drain(..);
    let mut taken = Taken::default();
    for output in bench.outputs.drain(..) {
        taken.lines.push(match output {
            Output::Frame { at } => {
                let frame = frames
                    .next()
                    .ok_or_else(|| io::Error::other("the bench holds no frame for an output"))?;
                let line = format!("{at} frame {}", digest(&frame));
                taken.frame = Some(frame);
                line
            }
            Output::Motor { at, drive } => {
                let drive = match drive {
                    Drive::Coast => "coast",
                    Drive::Spin => "spin",
                    Drive::Brake => "brake",
                };
                format!("{at} motor {drive}")
            }
            Output::Report { at, report } => format!("{at} report {}", taken_words(report)),
            Output::Radio { at, host, report } => {
                format!("{at} radio {} {}", host.number(), taken_words(report))
            }
            Output::Pair { at, host } => format!("{at} pair {}", host.number()),
            Output::Brightness { at, level } => format!("{at} brightness {level}"),
            Output::Pixels { at, lit } => format!("{at} pixels {}", if lit { "on" } else { "off" }),
            Output::Store { at, record } => {
                let bytes: String = record.iter().map(|byte| format!("{byte:02x}")).collect();
                format!("{at} store {bytes}")
            }
            Output::CredentialsKept { at, lengths } => {
                format!("{at} credentials kept {}", length_words(lengths))
            }
            Output::Wifi { at, step } => match step {
                WifiStep::Join(lengths) => format!("{at} wifi join {}", length_words(lengths)),
                WifiStep::Leave => format!("{at} wifi leave"),
            },
            Output::Time { at, seconds } => match seconds {
                Some(seconds) => format!("{at} time {seconds}"),
                None => format!("{at} time none"),
            },
            Output::CredentialsForgotten { at } => format!("{at} credentials forgotten"),
            // A reply starts with its own word and holds no byte of a passphrase.
            Output::Console { at, reply } => format!("{at} {reply}"),
            Output::Update { at, step } => match step {
                UpdateStep::Opened(length) => format!("{at} update opened {length}"),
                UpdateStep::Wrote(count) => format!("{at} update wrote {count}"),
                UpdateStep::Finished => format!("{at} update finished"),
                UpdateStep::Abandoned => format!("{at} update abandoned"),
                UpdateStep::Boots => format!("{at} update boots"),
            },
            Output::Midi { at, packet } => {
                let bytes: String = packet.iter().map(|byte| format!("{byte:02x}")).collect();
                format!("{at} midi {bytes}")
            }
            Output::Amplifier { at, on } => {
                format!("{at} amplifier {}", if on { "on" } else { "off" })
            }
            Output::Input { at, on } => {
                format!("{at} input {}", if on { "on" } else { "off" })
            }
            Output::SoundStart { at } => format!("{at} sound starts"),
            Output::SoundEnd { at, burst } => {
                let lost = match burst.lost {
                    0 => String::new(),
                    lost => format!(" lost {lost}"),
                };
                format!("{at} sound ends {} {}{lost}", burst.samples, burst.peak)
            }
        });
    }
    Ok(taken)
}

/// Runs the production tasks under a profile and plays the steps of a script.
///
/// A replay reads no wall clock, so the same steps give the same recording.
///
/// # Errors
///
/// Returns an error when the tasks never go quiet.
pub fn replay(profile: &Profile, steps: &[Step]) -> io::Result<Recording> {
    session(profile, |bench| {
        play(bench, steps)?;
        let Taken { lines, frame } = take(bench)?;
        Ok(Recording { lines, frame })
    })
}

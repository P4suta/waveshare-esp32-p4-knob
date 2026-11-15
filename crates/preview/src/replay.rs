use crate::{
    board::{Bench, Output},
    script::Step,
};
use device_core::binding::Profile;
use device_runtime::ports::Drive;
use sha2::{Digest, Sha256};
use std::{fmt, io};

/// How long a `tap` rests its finger, in microseconds.
const TAP_US: u64 = 60_000;

/// The word after the time in a line of a log, one for each output.
pub const OUTPUTS: [&str; 3] = ["frame", "motor", "report"];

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
    /// A `report` line ends with the report identifier and the payload bytes that the host took.
    #[must_use]
    pub fn log(&self) -> String {
        self.lines.iter().map(|line| format!("{line}\n")).collect()
    }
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
    }
}

/// Writes one output as a line of the log.
fn line(output: Output, frames: &[Vec<u8>]) -> io::Result<String> {
    Ok(match output {
        Output::Frame { at, index } => {
            let frame = frames
                .get(index)
                .ok_or_else(|| io::Error::other("the bench holds no frame for an output"))?;
            format!("{at} frame {}", digest(frame))
        }
        Output::Motor { at, drive } => {
            let drive = match drive {
                Drive::Coast => "coast",
                Drive::Spin => "spin",
                Drive::Brake => "brake",
            };
            format!("{at} motor {drive}")
        }
        Output::Report { at, report } => {
            let bytes: String = report
                .payload()
                .as_bytes()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            format!("{at} report {} {bytes}", report.id() as u8)
        }
    })
}

/// Runs the production tasks under a profile and plays the steps of a script.
///
/// A replay reads no wall clock, so the same steps give the same recording.
///
/// # Errors
///
/// Returns an error when the tasks never go quiet.
pub fn replay(profile: &Profile, steps: &[Step]) -> io::Result<Recording> {
    crate::bench!(_rig, bench, *profile);
    for step in steps {
        apply(&mut bench, *step)?;
    }
    let lines = bench
        .outputs
        .iter()
        .map(|output| line(*output, &bench.frames))
        .collect::<io::Result<_>>()?;
    Ok(Recording {
        lines,
        frame: bench.frames.pop(),
    })
}

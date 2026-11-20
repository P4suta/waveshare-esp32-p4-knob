//! The words of `knobctl dial` and the line that it prints for each turn and tap of the dial.

use crate::client::Answer;
use device_core::host::{Dial, DialFault};
use std::fmt;

/// The lowest bound of a dial whose words name none.
pub const LOWEST: i16 = 0;
/// The highest bound of a dial whose words name none.
pub const HIGHEST: i16 = 100;

/// Why the words of `knobctl dial` name no dial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialWordsFault {
    /// The words fit no form of the options.
    Usage(String),
    /// The core refuses the label, the bounds, or the value.
    Dial(DialFault),
}

impl fmt::Display for DialWordsFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(problem) => formatter.write_str(problem),
            Self::Dial(fault) => write!(formatter, "the device takes no such dial: {fault:?}"),
        }
    }
}

impl std::error::Error for DialWordsFault {}

/// Reads the options `--label`, `--value`, `--min`, and `--max`, and judges the dial with the constructor of the core.
///
/// # Errors
///
/// Returns a usage fault for words outside the options, and the fault of the core for a dial that it refuses.
pub fn request(words: &[&str]) -> Result<Dial, DialWordsFault> {
    let usage = |problem: &str| DialWordsFault::Usage(problem.to_owned());
    let mut label = None;
    let mut numbers: [Option<i16>; 3] = [None; 3];
    let mut rest = words;
    while let [option, value, after @ ..] = rest {
        let place = match *option {
            "--label" => {
                if label.replace(*value).is_some() {
                    return Err(usage("dial takes --label once"));
                }
                rest = after;
                continue;
            }
            "--value" => 0,
            "--min" => 1,
            "--max" => 2,
            _ => return Err(usage("dial takes --label, --value, --min, and --max")),
        };
        let number = value.parse().map_err(|_| {
            usage("a value and a bound of a dial take whole numbers from -32768 to 32767")
        })?;
        if numbers
            .get_mut(place)
            .and_then(|slot| slot.replace(number))
            .is_some()
        {
            return Err(usage("dial takes each option once"));
        }
        rest = after;
    }
    if !rest.is_empty() {
        return Err(usage("each option of dial takes one word after it"));
    }
    let label = label.ok_or_else(|| usage("dial needs --label"))?;
    let [value, lowest, highest] = numbers;
    let lowest = lowest.unwrap_or(LOWEST);
    Dial::new(
        label.as_bytes(),
        lowest,
        highest.unwrap_or(HIGHEST),
        value.unwrap_or(lowest),
    )
    .map_err(DialWordsFault::Dial)
}

/// The line that `knobctl dial` prints for a turn or a tap, or none for the close of the dial and every other answer.
///
/// A turn names its direction as `+1` or `-1` and the value after it, and a tap names the value that it pressed.
#[must_use]
pub fn line(answer: &Answer) -> Option<String> {
    match answer {
        Answer::Turned { clockwise, value } => Some(format!(
            "turn {} {value}",
            if *clockwise { "+1" } else { "-1" }
        )),
        Answer::Tapped { value } => Some(format!("tap {value}")),
        Answer::Welcome { .. }
        | Answer::Record { .. }
        | Answer::Action { .. }
        | Answer::Written { .. }
        | Answer::Refused { .. }
        | Answer::Kept
        | Answer::Forgotten
        | Answer::Opened
        | Answer::Taken { .. }
        | Answer::Updated
        | Answer::Shown
        | Answer::Closed => None,
    }
}

use crate::board::{Key, Part, Turn};
use device_core::{input::contact::Point, layout::PANEL, mqtt::Status, power::Charge};
use host_link::message::{DIAL_LABEL_LIMIT, GAUGE_LABEL_LIMIT, GAUGES_LIMIT};
use std::fmt;

/// The most lines that one script holds.
pub const LINES: usize = 4_096;
/// The longest time that one `wait` lets pass, in milliseconds.
pub const LONGEST_WAIT_MS: u32 = 600_000;
/// The shortest time that one `swipe` takes, which is one reading of the capacitive controller.
pub const SHORTEST_SWIPE_MS: u32 = 10;
/// The longest time that one `swipe` takes, in milliseconds.
pub const LONGEST_SWIPE_MS: u32 = 5_000;
/// The most detents that one `turn` covers.
pub const MOST_DETENTS: u32 = 100;
/// The most samples that one `lose` line adds, which passes the largest counter that a line of the program page shows in full.
pub const MOST_LOST: u32 = 100_000;
/// The largest percentage that one `battery` line sets.
pub const FULL_BATTERY: u32 = 100;

/// The first word of every script command.
pub const COMMANDS: [&str; 21] = [
    "wait",
    "turn",
    "press",
    "link",
    "touch",
    "lift",
    "tap",
    "swipe",
    "battery",
    "tilt",
    "voice",
    "fail",
    "lose",
    "radio",
    "network",
    "console",
    "host",
    "dial",
    "gauges",
    "broker",
    "assistant",
];

/// The words of a label on a script line, up to the longest label of a dial that the host link carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Label {
    bytes: [u8; DIAL_LABEL_LIMIT],
    length: usize,
}

impl Label {
    /// Takes up to [`DIAL_LABEL_LIMIT`] bytes, and the device judges their characters.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let mut bytes = [0; DIAL_LABEL_LIMIT];
        bytes
            .get_mut(..text.len())?
            .copy_from_slice(text.as_bytes());
        (!text.is_empty()).then_some(Self {
            bytes,
            length: text.len(),
        })
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        self.bytes.get(..self.length).unwrap_or_default()
    }
}

/// What a `dial` line asks of the dial, as a program on the host would.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialStep {
    /// Shows a dial between two bounds at a value, with the rest of the line as its label.
    Show {
        lowest: i16,
        highest: i16,
        value: i16,
        label: Label,
    },
    /// Sets the value of the dial.
    Set { value: i16 },
    /// Closes the dial.
    Close,
}

/// The gauges of a `gauges` line, each a label of one word and a percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GaugeLine {
    gauges: [(Label, u8); GAUGES_LIMIT],
    count: usize,
}

impl GaugeLine {
    /// The label and the percentage of each gauge in order.
    #[must_use]
    pub fn gauges(&self) -> &[(Label, u8)] {
        self.gauges.get(..self.count).unwrap_or_default()
    }
}

/// One step of an event script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Lets time pass.
    Wait { ms: u32 },
    /// Turns the knob by whole detents.
    Turn { turn: Turn, detents: u32 },
    /// Presses and releases a side key.
    Press(Key),
    /// Raises or drops the link to the host.
    Link { up: bool },
    /// Puts a finger on a point of the panel, or moves it there.
    Touch(Point),
    /// Lifts the finger.
    Lift,
    /// Rests a finger on a point for a moment and lifts it.
    Tap(Point),
    /// Moves a finger from one point to another and lifts it.
    Swipe { from: Point, to: Point, ms: u32 },
    /// Sets what the power manager states about the battery.
    Battery(PowerInput),
    /// Turns the motion sensor a quarter turn about its X axis.
    Tilt,
    /// Gives the frames of the left and the right microphone these sizes from now on.
    Voice { sizes: [i16; 2] },
    /// Makes a part of the program fail at its start.
    Fail(Part),
    /// Adds samples that found the queue of the core full.
    Lose { samples: u32 },
    /// Raises or drops the link of the radio to its host.
    Radio { up: bool },
    /// Brings the access point of the Wi-Fi network up, or takes it down with the joined link.
    Network { up: bool },
    /// Types the rest of the line on the console, where each written `\t` stands for a tab.
    Console(String),
    /// Lets a program on the host arrive on the serial channel or leave it.
    Host { up: bool },
    /// Lets the program on the host show, set, or close a dial.
    Dial(DialStep),
    /// Lets the program on the host give its gauges.
    Gauges(GaugeLine),
    /// Raises the broker of the network or drops it with its connection.
    Broker { up: bool },
    /// Lets Home Assistant publish its status on the broker.
    Assistant(Status),
}

/// What a `battery` line sets on the power manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerInput {
    /// A connected battery at a percentage, with what its charger does.
    Connected { percent: u8, charge: Charge },
    /// No connected battery.
    Absent,
}

/// Why a script line names no step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// No command has the first word of the line.
    Unknown,
    /// The command needs another argument.
    Missing,
    /// The command takes fewer arguments.
    Surplus,
    /// An argument is neither a number nor a word that the command knows.
    Malformed,
    /// A number lies outside the range of its argument.
    Range,
    /// The script holds more lines than a replay takes.
    Lines,
}

/// The line of a script that names no step, counted from one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptFault {
    pub line: usize,
    pub reason: Reason,
}

impl fmt::Display for ScriptFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self.reason {
            Reason::Unknown => "names no command",
            Reason::Missing => "lacks an argument",
            Reason::Surplus => "has a surplus argument",
            Reason::Malformed => "has an argument that its command can't read",
            Reason::Range => "has a number outside its range",
            Reason::Lines => "exceeds the lines of one script",
        };
        write!(formatter, "script line {} {reason}", self.line)
    }
}

impl std::error::Error for ScriptFault {}

/// Reads a script into its steps.
///
/// A line holds one command and its arguments between spaces.
/// An empty line and a line that starts with `#` name no step.
///
/// # Errors
///
/// Returns the first line that names no step, and no step of the script then counts.
pub fn parse(text: &str) -> Result<Vec<Step>, ScriptFault> {
    let mut steps = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let fault = |reason| ScriptFault {
            line: index + 1,
            reason,
        };
        if index >= LINES {
            return Err(fault(Reason::Lines));
        }
        // A typed line keeps its spaces, so it skips the split into words.
        if let Some(typed) = typed(line) {
            steps.push(Step::Console(typed.replace("\\t", "\t")));
            continue;
        }
        let mut words = line.split_ascii_whitespace();
        match words.next() {
            Some(command) if !command.starts_with('#') => {
                steps.push(step(command, &mut words).map_err(fault)?);
            }
            Some(_) | None => {}
        }
    }
    Ok(steps)
}

/// Reads the arguments of one command.
fn step<'a>(command: &str, words: &mut impl Iterator<Item = &'a str>) -> Result<Step, Reason> {
    if !COMMANDS.contains(&command) {
        return Err(Reason::Unknown);
    }
    let step = match command {
        "wait" => Step::Wait {
            ms: number(word(words)?, 1, LONGEST_WAIT_MS)?,
        },
        "turn" => Step::Turn {
            turn: match word(words)? {
                "cw" => Turn::Clockwise,
                "ccw" => Turn::Counterclockwise,
                _ => return Err(Reason::Malformed),
            },
            detents: words
                .next()
                .map_or(Ok(1), |text| number(text, 1, MOST_DETENTS))?,
        },
        "press" => Step::Press(match word(words)? {
            "boot" => Key::Boot,
            "power" => Key::Power,
            _ => return Err(Reason::Malformed),
        }),
        "link" => Step::Link {
            up: match word(words)? {
                "up" => true,
                "down" => false,
                _ => return Err(Reason::Malformed),
            },
        },
        "touch" => Step::Touch(point(words)?),
        "lift" => Step::Lift,
        "tap" => Step::Tap(point(words)?),
        "swipe" => Step::Swipe {
            from: point(words)?,
            to: point(words)?,
            ms: number(word(words)?, SHORTEST_SWIPE_MS, LONGEST_SWIPE_MS)?,
        },
        "battery" => Step::Battery(match word(words)? {
            "absent" => PowerInput::Absent,
            percent => PowerInput::Connected {
                percent: number(percent, 0, FULL_BATTERY)
                    .and_then(|value| u8::try_from(value).map_err(|_| Reason::Range))?,
                charge: match word(words)? {
                    "charging" => Charge::Charging,
                    "charged" => Charge::Charged,
                    "discharging" => Charge::Discharging,
                    "idle" => Charge::Idle,
                    _ => return Err(Reason::Malformed),
                },
            },
        }),
        "tilt" => Step::Tilt,
        "voice" => {
            let mut size = || {
                number(word(words)?, 0, u32::from(i16::MAX.unsigned_abs()))
                    .and_then(|value| i16::try_from(value).map_err(|_| Reason::Range))
            };
            Step::Voice {
                sizes: [size()?, size()?],
            }
        }
        "fail" => Step::Fail(match word(words)? {
            "usb" => Part::Usb,
            "guard" => Part::Guard,
            "store" => Part::Store,
            "stream" => Part::Stream,
            _ => return Err(Reason::Malformed),
        }),
        "lose" => Step::Lose {
            samples: number(word(words)?, 1, MOST_LOST)?,
        },
        "radio" => Step::Radio {
            up: match word(words)? {
                "up" => true,
                "down" => false,
                _ => return Err(Reason::Malformed),
            },
        },
        "network" => Step::Network {
            up: match word(words)? {
                "up" => true,
                "down" => false,
                _ => return Err(Reason::Malformed),
            },
        },
        "broker" => Step::Broker {
            up: match word(words)? {
                "up" => true,
                "down" => false,
                _ => return Err(Reason::Malformed),
            },
        },
        "assistant" => Step::Assistant(match word(words)? {
            "online" => Status::Online,
            "offline" => Status::Offline,
            _ => return Err(Reason::Malformed),
        }),
        "host" => Step::Host {
            up: match word(words)? {
                "up" => true,
                "down" => false,
                _ => return Err(Reason::Malformed),
            },
        },
        "dial" => Step::Dial(match word(words)? {
            "show" => {
                let lowest = signed(word(words)?)?;
                let highest = signed(word(words)?)?;
                let value = signed(word(words)?)?;
                // The label takes the rest of the line, so no word of the line is surplus.
                let rest: Vec<&str> = words.by_ref().collect();
                if rest.is_empty() {
                    return Err(Reason::Missing);
                }
                DialStep::Show {
                    lowest,
                    highest,
                    value,
                    label: Label::new(&rest.join(" ")).ok_or(Reason::Range)?,
                }
            }
            "set" => DialStep::Set {
                value: signed(word(words)?)?,
            },
            "close" => DialStep::Close,
            _ => return Err(Reason::Malformed),
        }),
        "gauges" => Step::Gauges(gauge_line(words)?),
        _ => return Err(Reason::Unknown),
    };
    if words.next().is_some() {
        return Err(Reason::Surplus);
    }
    Ok(step)
}

/// The text after the word `console` and one space, or an empty text for the word alone.
fn typed(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("console")?;
    match rest.strip_prefix(' ') {
        Some(text) => Some(text),
        None => rest.trim_end().is_empty().then_some(""),
    }
}

fn word<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<&'a str, Reason> {
    words.next().ok_or(Reason::Missing)
}

/// Reads a number that holds digits alone and lies between two bounds.
fn number(text: &str, lowest: u32, highest: u32) -> Result<u32, Reason> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Reason::Malformed);
    }
    text.parse()
        .ok()
        .filter(|value| (lowest..=highest).contains(value))
        .ok_or(Reason::Range)
}

/// Reads a 16-bit integer that holds digits alone after an optional minus sign.
fn signed(text: &str) -> Result<i16, Reason> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Reason::Malformed);
    }
    text.parse().map_err(|_| Reason::Range)
}

/// Reads one to four gauges, each a label of one word and a percentage.
fn gauge_line<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<GaugeLine, Reason> {
    let mut line = GaugeLine {
        gauges: [(Label::new("-").ok_or(Reason::Malformed)?, 0); GAUGES_LIMIT],
        count: 0,
    };
    while let Some(label) = words.next() {
        let place = line.gauges.get_mut(line.count).ok_or(Reason::Surplus)?;
        let percent = number(word(words)?, 0, 100)
            .and_then(|percent| u8::try_from(percent).map_err(|_| Reason::Range))?;
        if label.len() > GAUGE_LABEL_LIMIT {
            return Err(Reason::Range);
        }
        *place = (Label::new(label).ok_or(Reason::Range)?, percent);
        line.count += 1;
    }
    if line.count == 0 {
        return Err(Reason::Missing);
    }
    Ok(line)
}

/// Reads a point of the panel from two numbers.
fn point<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<Point, Reason> {
    let last = u32::from(PANEL.diameter - 1);
    let mut axis = || {
        number(word(words)?, 0, last)
            .and_then(|value| u16::try_from(value).map_err(|_| Reason::Range))
    };
    Ok(Point {
        x: axis()?,
        y: axis()?,
    })
}

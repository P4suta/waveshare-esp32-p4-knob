use crate::{
    image::ImageFault,
    replay::{NoFrame, Recording},
};
use std::{
    ffi::OsString,
    fmt,
    net::SocketAddr,
    num::NonZeroU32,
    path::{Path, PathBuf},
};

/// The options of the simulator, each of which takes a value.
pub const OPTIONS: [&str; 8] = [
    "--replay",
    "--frames",
    "--png",
    "--raw",
    "--log",
    "--serial",
    "--card",
    "--browser",
];

/// How a person calls the simulator.
pub const HELP: &str = "\
Usage: sim [--replay SCRIPT] [--frames COUNT] [--serial SOCKET] [--card DIRECTORY]
       sim --browser ADDRESS [--replay SCRIPT] [--serial SOCKET] [--card DIRECTORY]
       sim --replay SCRIPT [--png FILE] [--raw FILE] [--log FILE]

Without a file to write, a window shows the panel.
  --replay SCRIPT  play an event script first
  --frames COUNT   close the window after this many frames
  --serial SOCKET  listen on a local socket that stands in for the serial port of the device
  --card DIRECTORY let a directory stand for a card in the card slot
  --browser ADDRESS show the panel to a browser at this loopback address, such as 127.0.0.1:8466, in place of the window
With a file to write, no window opens.
  --png FILE       write the last frame as an image
  --raw FILE       write the last frame as the panel took it
  --log FILE       write each brightness, frame digest, motor drive, report, and stored record with its time
  --help, -h       print this text";

/// The files that one replay writes without a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    pub script: PathBuf,
    pub png: Option<PathBuf>,
    pub raw: Option<PathBuf>,
    pub log: Option<PathBuf>,
}

/// Why a recording gave no file of an export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportFault {
    Frame(NoFrame),
    Image(ImageFault),
}

impl fmt::Display for ExportFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Frame(fault) => fault.fmt(formatter),
            Self::Image(fault) => fault.fmt(formatter),
        }
    }
}

impl std::error::Error for ExportFault {}

impl Export {
    /// States each file of the export with its bytes, in the order image, frame, and log.
    ///
    /// # Errors
    ///
    /// Returns a fault when a file needs a frame and the recording holds none, and no file counts then.
    pub fn files(&self, recording: &Recording) -> Result<Vec<(&Path, Vec<u8>)>, ExportFault> {
        let frame = || recording.frame().map_err(ExportFault::Frame);
        let mut files = Vec::new();
        if let Some(path) = &self.png {
            let image = crate::image::png(frame()?).map_err(ExportFault::Image)?;
            files.push((path.as_path(), image));
        }
        if let Some(path) = &self.raw {
            files.push((path.as_path(), frame()?.to_vec()));
        }
        if let Some(path) = &self.log {
            files.push((path.as_path(), recording.log().into_bytes()));
        }
        Ok(files)
    }
}

/// What one run of the simulator does, as its arguments state it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Prints how to call the program.
    Help,
    /// Replays a script and writes files without a window.
    Export(Export),
    /// Shows the panel in a window, after an optional script.
    Window {
        script: Option<PathBuf>,
        frames: Option<NonZeroU32>,
        /// The local socket that stands in for the serial port of the device.
        serial: Option<PathBuf>,
        /// The directory that stands for a card in the card slot.
        card: Option<PathBuf>,
    },
    /// Serves the panel to a browser at a loopback address, after an optional script.
    Browser {
        address: SocketAddr,
        script: Option<PathBuf>,
        serial: Option<PathBuf>,
        card: Option<PathBuf>,
    },
}

/// Why a list of arguments states no plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanFault {
    /// No option has this name.
    Unknown(String),
    /// The option lacks its value.
    Missing(&'static str),
    /// The option appears twice.
    Repeated(&'static str),
    /// The value of the option is no whole number from one.
    Malformed(&'static str),
    /// The option writes a file, and no script gives it a replay.
    NeedsScript(&'static str),
    /// An option of the window came with a file to write, and such a run opens no window.
    NeedsWindow(&'static str),
    /// The address of the browser names no loopback address and port, so another machine could reach it.
    Loopback,
}

impl fmt::Display for PlanFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(argument) => write!(formatter, "unknown option: {argument}"),
            Self::Missing(option) => write!(formatter, "{option} needs a value"),
            Self::Repeated(option) => write!(formatter, "{option} appears twice"),
            Self::Malformed(option) => write!(formatter, "{option} takes a whole number from 1"),
            Self::NeedsScript(option) => write!(formatter, "{option} needs --replay"),
            Self::NeedsWindow(option) => {
                write!(formatter, "{option} applies to a run with a window")
            }
            Self::Loopback => formatter.write_str(
                "--browser takes a loopback address with a port, such as 127.0.0.1:8466",
            ),
        }
    }
}

impl std::error::Error for PlanFault {}

impl Plan {
    /// Reads every argument into one plan, so the order of the options changes nothing.
    ///
    /// # Errors
    ///
    /// Returns the first reason why the arguments state no plan.
    pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Self, PlanFault> {
        let arguments: Vec<OsString> = arguments.into_iter().collect();
        if arguments
            .iter()
            .any(|argument| argument == "--help" || argument == "-h")
        {
            return Ok(Self::Help);
        }
        let mut values = Values::default();
        let mut rest = arguments.into_iter();
        while let Some(argument) = rest.next() {
            let (option, slot) = argument
                .to_str()
                .and_then(|name| values.slot(name))
                .ok_or_else(|| PlanFault::Unknown(argument.to_string_lossy().into_owned()))?;
            let value = rest
                .next()
                .filter(|value| !value.to_string_lossy().starts_with("--"))
                .ok_or(PlanFault::Missing(option))?;
            if slot.replace(value).is_some() {
                return Err(PlanFault::Repeated(option));
            }
        }
        let frames = values
            .frames
            .map(|text| whole(&text).ok_or(PlanFault::Malformed("--frames")))
            .transpose()?;
        let script = values.replay.map(PathBuf::from);
        let serial = values.serial.map(PathBuf::from);
        let card = values.card.map(PathBuf::from);
        let written = [
            ("--png", values.png.is_some()),
            ("--raw", values.raw.is_some()),
            ("--log", values.log.is_some()),
        ];
        let writes = written
            .iter()
            .find(|(_, stated)| *stated)
            .map(|(option, _)| *option);
        if let Some(text) = values.browser {
            let address = text
                .to_str()
                .and_then(|text| text.parse::<SocketAddr>().ok())
                .filter(|address| address.ip().is_loopback())
                .ok_or(PlanFault::Loopback)?;
            if writes.is_some() {
                return Err(PlanFault::NeedsWindow("--browser"));
            }
            if frames.is_some() {
                return Err(PlanFault::NeedsWindow("--frames"));
            }
            return Ok(Self::Browser {
                address,
                script,
                serial,
                card,
            });
        }
        let Some(option) = writes else {
            return Ok(Self::Window {
                script,
                frames,
                serial,
                card,
            });
        };
        let script = script.ok_or(PlanFault::NeedsScript(option))?;
        if frames.is_some() {
            return Err(PlanFault::NeedsWindow("--frames"));
        }
        if serial.is_some() {
            return Err(PlanFault::NeedsWindow("--serial"));
        }
        if card.is_some() {
            return Err(PlanFault::NeedsWindow("--card"));
        }
        Ok(Self::Export(Export {
            script,
            png: values.png.map(PathBuf::from),
            raw: values.raw.map(PathBuf::from),
            log: values.log.map(PathBuf::from),
        }))
    }
}

/// The value of each option that takes one.
#[derive(Default)]
struct Values {
    replay: Option<OsString>,
    frames: Option<OsString>,
    png: Option<OsString>,
    raw: Option<OsString>,
    log: Option<OsString>,
    serial: Option<OsString>,
    card: Option<OsString>,
    browser: Option<OsString>,
}

impl Values {
    /// The place of an option's value, with the name of the option for a fault.
    fn slot(&mut self, name: &str) -> Option<(&'static str, &mut Option<OsString>)> {
        match name {
            "--replay" => Some(("--replay", &mut self.replay)),
            "--frames" => Some(("--frames", &mut self.frames)),
            "--png" => Some(("--png", &mut self.png)),
            "--raw" => Some(("--raw", &mut self.raw)),
            "--log" => Some(("--log", &mut self.log)),
            "--serial" => Some(("--serial", &mut self.serial)),
            "--card" => Some(("--card", &mut self.card)),
            "--browser" => Some(("--browser", &mut self.browser)),
            _ => None,
        }
    }
}

/// Reads a whole number from one that holds digits alone.
fn whole(text: &OsString) -> Option<NonZeroU32> {
    let text = text.to_str()?;
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

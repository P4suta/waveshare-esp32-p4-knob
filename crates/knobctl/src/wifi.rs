//! The words and the passphrase of `knobctl wifi`, whose faults name no byte of the passphrase.

use device_core::wifi::{Credentials, Passphrase, PassphraseFault, Ssid, SsidFault};
use std::{
    fmt,
    io::{self, BufRead},
};

/// What `knobctl wifi` asks of the device.
#[derive(Debug, PartialEq, Eq)]
pub enum Request {
    /// Keep the credentials of one network in place of the ones before.
    Keep(Credentials),
    /// Forget the kept credentials.
    Forget,
}

/// Why the words and the input of `knobctl wifi` name no request.
///
/// A fault holds no byte of the input, so neither its text nor its debug form can show the passphrase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiFault {
    /// The words fit none of the three forms.
    Usage,
    /// The network name breaks a rule of the core.
    Ssid(SsidFault),
    /// The first line of the input holds no passphrase.
    NoPassphrase,
    /// The input failed with an error of this sort.
    Input(io::ErrorKind),
    /// The passphrase of this many bytes breaks a rule of the core.
    Passphrase {
        fault: PassphraseFault,
        length: usize,
    },
}

impl fmt::Display for WifiFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage => formatter
                .write_str("wifi takes a network name, --open and a network name, or --forget"),
            Self::Ssid(SsidFault::Empty) => formatter.write_str("the network name holds no octet"),
            Self::Ssid(SsidFault::Long) => {
                formatter.write_str("the network name holds more than 32 octets")
            }
            Self::Ssid(SsidFault::Zero) => formatter.write_str("the network name holds a zero octet"),
            Self::NoPassphrase => formatter.write_str(
                "the first line of the input holds no passphrase, and --open names an open network",
            ),
            Self::Input(kind) => write!(formatter, "the input failed: {kind}"),
            Self::Passphrase {
                fault: PassphraseFault::Short | PassphraseFault::Long,
                length,
            } => write!(
                formatter,
                "the passphrase holds {length} bytes, and it takes 8 to 63 characters or 64 hexadecimal digits"
            ),
            Self::Passphrase {
                fault: PassphraseFault::Character,
                ..
            } => formatter.write_str("the passphrase holds a byte outside the characters from 32 to 126"),
            Self::Passphrase {
                fault: PassphraseFault::Digit,
                ..
            } => formatter.write_str(
                "the 64 characters of the passphrase form no key, because one isn't a hexadecimal digit",
            ),
        }
    }
}

impl std::error::Error for WifiFault {}

/// Reads the request of the words after `wifi`, and the passphrase of a protected network from the first line of the input.
///
/// The line ends at its first line feed, a carriage return before that feed leaves with it, and every other byte belongs to the passphrase.
/// An open network and a forget leave the input unread, and a name that the core refuses fails before the input.
///
/// # Errors
///
/// Returns a fault for words outside the three forms, a name or a passphrase that the core refuses, and an input without a passphrase.
pub fn request(words: &[&str], mut input: impl BufRead) -> Result<Request, WifiFault> {
    match words {
        ["--forget"] => Ok(Request::Forget),
        ["--open", name] => Ok(Request::Keep(Credentials::open(ssid(name)?))),
        [name] if !name.starts_with("--") => {
            let ssid = ssid(name)?;
            let mut line = Vec::new();
            input
                .read_until(b'\n', &mut line)
                .map_err(|error| WifiFault::Input(error.kind()))?;
            if line.last() == Some(&b'\n') {
                line.pop();
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
            }
            if line.is_empty() {
                return Err(WifiFault::NoPassphrase);
            }
            let passphrase = Passphrase::new(&line).map_err(|fault| WifiFault::Passphrase {
                fault,
                length: line.len(),
            })?;
            Ok(Request::Keep(Credentials::protected(ssid, passphrase)))
        }
        _ => Err(WifiFault::Usage),
    }
}

fn ssid(name: &str) -> Result<Ssid, WifiFault> {
    Ssid::new(name.as_bytes()).map_err(WifiFault::Ssid)
}

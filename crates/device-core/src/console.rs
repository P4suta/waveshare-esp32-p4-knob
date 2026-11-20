//! The text console of the `knob` program on the serial side of the plug.
//!
//! A person types a line, and the program replies with one line of its own.
//! A line can hold the passphrase of a network or the address and the password of a broker, so no debug form, fault, or reply shows a byte of them.

use crate::{
    broker::{self, AddressFault, Broker, HostFault, PortFault, Secret, SecretFault},
    diagnostics::{LinkCounters, TimeSync, WifiReading},
    mqtt::ClientPhase,
    wifi::{Credentials, Lengths, Passphrase, PassphraseFault, Ssid, SsidFault, Station},
};
use core::fmt;

/// The most bytes that one console line holds, which the longest broker line of 207 bytes fits.
pub const LINE_CAPACITY: usize = 224;

/// Why the console drops a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineFault {
    /// The line holds more bytes than the console stores.
    TooLong,
    /// The line isn't UTF-8 text.
    NotText,
    /// The line holds a control character other than a tab.
    Control,
}

/// Collects console bytes into lines.
///
/// A line can hold a passphrase, so the debug form shows no byte of it.
pub struct LineBuffer {
    bytes: [u8; LINE_CAPACITY],
    length: usize,
    fault: Option<LineFault>,
}

impl LineBuffer {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: [0; LINE_CAPACITY],
            length: 0,
            fault: None,
        }
    }

    /// Takes one byte and returns the line that a line end completes.
    ///
    /// A carriage return and a line feed each end a line.
    pub fn push(&mut self, byte: u8) -> Option<Result<&str, LineFault>> {
        if byte == b'\n' || byte == b'\r' {
            let length = core::mem::take(&mut self.length);
            return Some(match self.fault.take() {
                Some(fault) => Err(fault),
                None => self
                    .bytes
                    .get(..length)
                    .and_then(|line| core::str::from_utf8(line).ok())
                    .ok_or(LineFault::NotText),
            });
        }
        if self.fault == Some(LineFault::TooLong) {
            return None;
        }
        if byte != b'\t' && byte.is_ascii_control() {
            self.fault = Some(LineFault::Control);
        }
        match self.bytes.get_mut(self.length) {
            Some(slot) => {
                *slot = byte;
                self.length += 1;
            }
            None => self.fault = Some(LineFault::TooLong),
        }
        None
    }

    /// Takes one byte, and at a line end hands the completed line to the handler and wipes the buffer before it returns.
    pub fn feed<R>(
        &mut self,
        byte: u8,
        handle: impl FnOnce(Result<&str, LineFault>) -> R,
    ) -> Option<R> {
        let handled = self.push(byte).map(handle);
        if handled.is_some() {
            self.wipe();
        }
        handled
    }

    /// Clears every stored byte, so no byte of a completed line stays in the buffer.
    pub fn wipe(&mut self) {
        self.bytes.fill(0);
        self.length = 0;
        self.fault = None;
    }

    /// Whether every stored byte is clear.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.bytes.iter().all(|byte| *byte == 0)
    }
}

impl Default for LineBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for LineBuffer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LineBuffer")
            .field("length", &self.length)
            .field("fault", &self.fault)
            .finish_non_exhaustive()
    }
}

/// One command of the console of the `knob` program.
///
/// A join holds credentials and a keep of a broker holds its password, which have no copy, so the command has none either.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// A line without text.
    Empty,
    Help,
    Info,
    /// Keeps the credentials of a network, whose name a tab separates from its passphrase, or of an open network without a tab.
    WifiJoin(Credentials),
    WifiForget,
    WifiStatus,
    /// Keeps the broker of an address and of the user and the password that tabs separate after it.
    BrokerKeep(Broker),
    BrokerForget,
    BrokerStatus,
}

/// Why a line is no command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandFault {
    /// No command has this spelling.
    Unknown,
    /// The core refuses the network name of a join.
    Name(SsidFault),
    /// The core refuses the passphrase of a join.
    Passphrase(PassphraseFault),
    /// The core refuses the host or the port of a broker.
    Address(AddressFault),
    /// The core refuses the user of a broker.
    User(SecretFault),
    /// The core refuses the password of a broker.
    Password(SecretFault),
}

impl Command {
    /// Reads one console line.
    ///
    /// # Errors
    ///
    /// Returns a fault that names the part of the line that no command accepts.
    pub fn parse(line: &str) -> Result<Self, CommandFault> {
        let line = line.trim_start();
        if let Some(arguments) = line.strip_prefix(JOIN) {
            // The passphrase keeps its spaces, so the line keeps them too.
            let (name, passphrase) = match arguments.split_once('\t') {
                Some((name, passphrase)) => (name, Some(passphrase)),
                None => (arguments, None),
            };
            let ssid = Ssid::new(name.as_bytes()).map_err(CommandFault::Name)?;
            return Ok(Self::WifiJoin(match passphrase {
                Some(passphrase) => Credentials::protected(
                    ssid,
                    Passphrase::new(passphrase.as_bytes()).map_err(CommandFault::Passphrase)?,
                ),
                None => Credentials::open(ssid),
            }));
        }
        let plain = line.trim_end();
        if plain == "broker forget" {
            return Ok(Self::BrokerForget);
        }
        if plain == "broker status" {
            return Ok(Self::BrokerStatus);
        }
        if let Some(arguments) = line.strip_prefix(BROKER) {
            return kept_broker(arguments).map(Self::BrokerKeep);
        }
        match plain {
            "" => Ok(Self::Empty),
            "help" => Ok(Self::Help),
            "info" => Ok(Self::Info),
            "wifi forget" => Ok(Self::WifiForget),
            "wifi status" => Ok(Self::WifiStatus),
            _ => Err(CommandFault::Unknown),
        }
    }
}

/// Reads the address of a broker with a user and a password after tabs.
///
/// The address drops its spaces, and the user and the password keep theirs, as a passphrase does.
fn kept_broker(arguments: &str) -> Result<Broker, CommandFault> {
    let mut parts = arguments.splitn(3, '\t');
    let address = parts.next().unwrap_or_default().trim();
    let (host, port) = broker::address(address).map_err(CommandFault::Address)?;
    let user = |text: &str| Secret::new(text.as_bytes()).map_err(CommandFault::User);
    let password = |text: &str| Secret::new(text.as_bytes()).map_err(CommandFault::Password);
    Ok(match (parts.next(), parts.next()) {
        (None, _) => Broker::anonymous(host, port),
        (Some(name), None) => Broker::with_user(host, port, user(name)?),
        (Some(name), Some(secret)) => {
            Broker::with_login(host, port, user(name)?, password(secret)?)
        }
    })
}

/// What the console replies to one line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Help,
    /// The store kept credentials with a name and a passphrase of these lengths.
    Kept(Lengths),
    Forgotten,
    /// The store refused a keep or a forget.
    StoreRefused,
    /// The link to the network and the last synchronization of the clock.
    Status(WifiReading),
    /// The version of the program, the slot of the profile, the counters of the host link, and the link to the network.
    Info {
        version: &'static str,
        slot: u8,
        link: LinkCounters,
        wifi: WifiReading,
    },
    Refused(CommandFault),
    Dropped(LineFault),
    /// The store kept a broker with a host, a user, and a password of these lengths.
    BrokerKept(broker::Lengths),
    BrokerForgotten,
    /// The store refused a keep or a forget of a broker.
    BrokerStoreRefused,
    /// Where the client of the broker stands.
    BrokerStatus(ClientPhase),
}

/// The start of each reply, which sets the replies apart from the log lines of the program.
const PREFIX: &str = "console ";
/// The start of a line that joins a network.
const JOIN: &str = "wifi join ";
/// The start of a line that keeps a broker.
const BROKER: &str = "broker ";

/// The word of a state of the station.
const fn station(reading: WifiReading) -> (&'static str, u16) {
    match reading.station {
        Station::Unset => ("unset", 0),
        Station::Joining { failures } => ("joining", failures),
        Station::Waiting { failures } => ("waiting", failures),
        // The sheet counts the failed joins, which a joined link leaves at zero.
        Station::Up { .. } => ("up", 0),
    }
}

/// The word of the last synchronization of the clock.
const fn synchronization(reading: WifiReading) -> &'static str {
    match reading.time {
        TimeSync::Unsynced => "unsynced",
        TimeSync::Synced => "synced",
        TimeSync::Failed => "failed",
    }
}

const fn name_fault(fault: SsidFault) -> &'static str {
    match fault {
        SsidFault::Empty => "empty",
        SsidFault::Long => "longer than 32 octets",
        SsidFault::Zero => "zero octet",
    }
}

const fn passphrase_fault(fault: PassphraseFault) -> &'static str {
    match fault {
        PassphraseFault::Short => "shorter than 8 characters",
        PassphraseFault::Long => "longer than 64 characters",
        PassphraseFault::Character => "character outside 32 to 126",
        PassphraseFault::Digit => "64 characters that aren't all hexadecimal digits",
    }
}

const fn host_fault(fault: HostFault) -> &'static str {
    match fault {
        HostFault::Empty => "empty",
        HostFault::Long => "longer than 64 bytes",
        HostFault::Character => "character outside letters, digits, hyphens, and dots",
        HostFault::Label => {
            "label that is empty, longer than 63 characters, or starts or ends with a hyphen"
        }
    }
}

const fn port_fault(fault: PortFault) -> &'static str {
    match fault {
        PortFault::Digits => "not decimal digits",
        PortFault::Zero => "zero",
        PortFault::Large => "larger than 65535",
    }
}

const fn secret_fault(fault: SecretFault) -> &'static str {
    match fault {
        SecretFault::Empty => "empty",
        SecretFault::Long => "longer than 64 characters",
        SecretFault::Character => "character outside 32 to 126",
    }
}

/// Writes a length, or `none` for a field that the broker lacks.
fn written(formatter: &mut fmt::Formatter<'_>, length: Option<u8>) -> fmt::Result {
    match length {
        Some(length) => write!(formatter, "{length}"),
        None => formatter.write_str("none"),
    }
}

const fn line_fault(fault: LineFault) -> &'static str {
    match fault {
        LineFault::TooLong => "too long",
        LineFault::NotText => "not text",
        LineFault::Control => "control character",
    }
}

impl fmt::Display for Reply {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(PREFIX)?;
        match *self {
            Self::Help => formatter.write_str(
                "commands: help, info, wifi join NAME<TAB>PASSPHRASE, wifi join NAME, wifi forget, wifi status, broker HOST[:PORT][<TAB>USER[<TAB>PASSWORD]], broker forget, broker status",
            ),
            Self::Kept(lengths) => {
                write!(formatter, "wifi kept name={} passphrase=", lengths.ssid)?;
                match lengths.passphrase {
                    Some(characters) => write!(formatter, "{characters}"),
                    None => formatter.write_str("open"),
                }
            }
            Self::Forgotten => formatter.write_str("wifi forgot"),
            Self::StoreRefused => formatter.write_str("wifi store refused"),
            Self::Status(reading) => {
                let (state, failures) = station(reading);
                write!(
                    formatter,
                    "wifi state={state} failures={failures} time={}",
                    synchronization(reading)
                )
            }
            Self::Info {
                version,
                slot,
                link,
                wifi,
            } => write!(
                formatter,
                "info version={version} slot={slot} frames={} refused={} departures={} wifi={} time={}",
                link.frames,
                link.refused,
                link.departures,
                station(wifi).0,
                synchronization(wifi)
            ),
            Self::Refused(CommandFault::Unknown) => {
                formatter.write_str("unknown command, and help lists the commands")
            }
            Self::Refused(CommandFault::Name(fault)) => {
                write!(formatter, "wifi refused the name: {}", name_fault(fault))
            }
            Self::Refused(CommandFault::Passphrase(fault)) => write!(
                formatter,
                "wifi refused the passphrase: {}",
                passphrase_fault(fault)
            ),
            Self::Dropped(fault) => write!(formatter, "line dropped: {}", line_fault(fault)),
            Self::BrokerKept(lengths) => {
                write!(
                    formatter,
                    "broker kept host={} port={} user=",
                    lengths.host, lengths.port
                )?;
                written(formatter, lengths.user)?;
                formatter.write_str(" password=")?;
                written(formatter, lengths.password)
            }
            Self::BrokerForgotten => formatter.write_str("broker forgot"),
            Self::BrokerStoreRefused => formatter.write_str("broker store refused"),
            Self::BrokerStatus(phase) => write!(
                formatter,
                "broker state={}",
                match phase {
                    ClientPhase::Unset => "unset",
                    ClientPhase::Parked => "waiting",
                    ClientPhase::Connecting => "connecting",
                    ClientPhase::Connected => "connected",
                }
            ),
            Self::Refused(CommandFault::Address(AddressFault::Host(fault))) => {
                write!(formatter, "broker refused the host: {}", host_fault(fault))
            }
            Self::Refused(CommandFault::Address(AddressFault::Port(fault))) => {
                write!(formatter, "broker refused the port: {}", port_fault(fault))
            }
            Self::Refused(CommandFault::User(fault)) => {
                write!(formatter, "broker refused the user: {}", secret_fault(fault))
            }
            Self::Refused(CommandFault::Password(fault)) => write!(
                formatter,
                "broker refused the password: {}",
                secret_fault(fault)
            ),
        }
    }
}

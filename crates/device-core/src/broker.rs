//! The broker that the device connects to for Home Assistant, whose host, user, and password leave the core through [`Broker::reveal`] and [`encode`] alone.
//!
//! A host is a name or an IPv4 address of labels between dots.
//! Section 2.3.1 of [RFC 1035](https://www.rfc-editor.org/rfc/rfc1035#section-2.3.1) gives a label up to 63 letters, digits, and hyphens that ends with a letter or a digit.
//! Section 2.1 of [RFC 1123](https://www.rfc-editor.org/rfc/rfc1123#section-2.1) lets a label start with a digit, so an address passes the same rule.
//! Section 4.2 of [Message Queuing Telemetry Transport (MQTT) Version 3.1.1](http://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html#_Toc398718098) names port 1883 for a connection without TLS.
//! The protocol takes a user as UTF-8 text and a password as binary data, and the core takes both as printable ASCII, so a console line can carry them.

use core::{fmt, num::NonZeroU16};

use crate::record::{self, CHECKSUM_BYTES, HEADER_BYTES, RecordFault};

/// The first bytes of every broker record.
pub const MAGIC: [u8; 4] = *b"P4KB";
/// The layout that this code writes and reads.
pub const FORMAT: u8 = 1;
/// The most bytes of a host, a bound of the core.
pub const HOST_CAPACITY: usize = 64;
/// The most bytes of one label of a host name.
pub const LABEL_CAPACITY: usize = 63;
/// The most characters of a user and of a password, a bound of the core.
pub const SECRET_CAPACITY: usize = 64;
/// The port that an address without one takes.
pub const DEFAULT_PORT: u16 = 1883;
/// The length of the longest record, which holds a full host, a user, and a password.
pub const RECORD_CAPACITY: usize = HEADER_BYTES
    + 1
    + HOST_CAPACITY
    + 2
    + 1
    + 1
    + SECRET_CAPACITY
    + 1
    + SECRET_CAPACITY
    + CHECKSUM_BYTES;

/// The kind byte of a record without a user.
const ANONYMOUS: u8 = 0;
/// The kind byte of a record with a user and no password.
const USER: u8 = 1;
/// The kind byte of a record with a user and a password.
const LOGIN: u8 = 2;
const FIRST_CHARACTER: u8 = 0x20;
const LAST_CHARACTER: u8 = 0x7E;

/// Why bytes are no host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostFault {
    Empty,
    /// The host holds more than [`HOST_CAPACITY`] bytes.
    Long,
    /// A byte lies outside the letters, the digits, the hyphen, and the dot.
    Character,
    /// A label is empty, longer than [`LABEL_CAPACITY`] bytes, or starts or ends with a hyphen.
    Label,
}

/// Why the text after the colon of an address is no port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortFault {
    /// The text is empty or holds a character other than a decimal digit.
    Digits,
    Zero,
    /// The number passes 65,535.
    Large,
}

/// Why a text is no address of a broker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressFault {
    Host(HostFault),
    Port(PortFault),
}

/// Why bytes are no user or password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretFault {
    Empty,
    /// The text holds more than [`SECRET_CAPACITY`] characters.
    Long,
    /// A character lies outside the range from 32 to 126.
    Character,
}

/// The name or the address of a broker, which no debug form shows.
#[derive(PartialEq, Eq)]
pub struct Host {
    bytes: [u8; HOST_CAPACITY],
    length: u8,
}

impl Host {
    /// Accepts a name or an address of letters, digits, hyphens, and dots up to [`HOST_CAPACITY`] bytes.
    ///
    /// # Errors
    ///
    /// Returns the fault of the length, then of the first character outside the rule, then of the first label outside its rule.
    pub fn new(text: &[u8]) -> Result<Self, HostFault> {
        let length = match text.len() {
            0 => return Err(HostFault::Empty),
            length @ 1..=HOST_CAPACITY => length,
            _ => return Err(HostFault::Long),
        };
        if !text
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.'))
        {
            return Err(HostFault::Character);
        }
        let fits = |label: &[u8]| {
            (1..=LABEL_CAPACITY).contains(&label.len())
                && label.first() != Some(&b'-')
                && label.last() != Some(&b'-')
        };
        if !text.split(|byte| *byte == b'.').all(fits) {
            return Err(HostFault::Label);
        }
        let mut bytes = [0; HOST_CAPACITY];
        bytes[..length].copy_from_slice(text);
        Ok(Self {
            bytes,
            length: length as u8,
        })
    }

    /// The bytes of the host.
    #[must_use]
    pub const fn length(&self) -> u8 {
        self.length
    }

    fn bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.length)]
    }
}

impl fmt::Debug for Host {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Host")
            .field("length", &self.length)
            .finish_non_exhaustive()
    }
}

/// A user or a password, which no debug form shows.
#[derive(PartialEq, Eq)]
pub struct Secret {
    bytes: [u8; SECRET_CAPACITY],
    length: u8,
}

impl Secret {
    /// Accepts 1 to [`SECRET_CAPACITY`] characters from 32 to 126.
    ///
    /// # Errors
    ///
    /// Returns the fault of the length, then of the first character outside the range.
    pub fn new(bytes: &[u8]) -> Result<Self, SecretFault> {
        let length = match bytes.len() {
            0 => return Err(SecretFault::Empty),
            length @ 1..=SECRET_CAPACITY => length,
            _ => return Err(SecretFault::Long),
        };
        if !bytes
            .iter()
            .all(|byte| matches!(byte, FIRST_CHARACTER..=LAST_CHARACTER))
        {
            return Err(SecretFault::Character);
        }
        let mut held = [0; SECRET_CAPACITY];
        held[..length].copy_from_slice(bytes);
        Ok(Self {
            bytes: held,
            length: length as u8,
        })
    }

    /// The characters of the user or the password.
    #[must_use]
    pub const fn length(&self) -> u8 {
        self.length
    }

    fn bytes(&self) -> &[u8] {
        &self.bytes[..usize::from(self.length)]
    }
}

/// The text of bytes that a constructor accepted as ASCII.
fn text(bytes: &[u8]) -> &str {
    core::str::from_utf8(bytes).unwrap_or_default()
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Secret")
            .field("length", &self.length)
            .finish_non_exhaustive()
    }
}

/// What the client of the broker needs to connect: a host, a port, and a user with an optional password, or no user.
#[derive(PartialEq, Eq)]
pub struct Broker {
    host: Host,
    port: NonZeroU16,
    user: Option<Secret>,
    password: Option<Secret>,
}

impl Broker {
    /// A broker that takes a connection without a user.
    #[must_use]
    pub const fn anonymous(host: Host, port: NonZeroU16) -> Self {
        Self {
            host,
            port,
            user: None,
            password: None,
        }
    }

    /// A broker that takes the user without a password.
    #[must_use]
    pub const fn with_user(host: Host, port: NonZeroU16, user: Secret) -> Self {
        Self {
            host,
            port,
            user: Some(user),
            password: None,
        }
    }

    /// A broker that takes the user with the password.
    #[must_use]
    pub const fn with_login(host: Host, port: NonZeroU16, user: Secret, password: Secret) -> Self {
        Self {
            host,
            port,
            user: Some(user),
            password: Some(password),
        }
    }

    /// Hands the fields to the client adapter, the one consumer that needs them.
    #[must_use]
    pub fn reveal(&self) -> Revealed<'_> {
        Revealed {
            host: text(self.host.bytes()),
            port: self.port.get(),
            user: self.user.as_ref().map(|user| text(user.bytes())),
            password: self
                .password
                .as_ref()
                .map(|password| text(password.bytes())),
        }
    }

    /// The lengths of the host, the user, and the password with the port, which a log shows in place of their bytes.
    #[must_use]
    pub fn lengths(&self) -> Lengths {
        Lengths {
            host: self.host.length,
            port: self.port.get(),
            user: self.user.as_ref().map(Secret::length),
            password: self.password.as_ref().map(Secret::length),
        }
    }
}

impl fmt::Debug for Broker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Broker")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("password", &self.password)
            .finish()
    }
}

/// The lengths of a broker without its bytes, with its port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lengths {
    /// The bytes of the host.
    pub host: u8,
    pub port: u16,
    /// The characters of the user, or none for a broker without a user.
    pub user: Option<u8>,
    /// The characters of the password, or none for a broker without a password.
    pub password: Option<u8>,
}

/// The fields of a broker for the client adapter, without a debug form.
pub struct Revealed<'a> {
    pub host: &'a str,
    pub port: u16,
    pub user: Option<&'a str>,
    pub password: Option<&'a str>,
}

/// Reads an address as a host with an optional port after a colon, and [`DEFAULT_PORT`] without one.
///
/// # Errors
///
/// Returns the fault of the host, then of the port.
pub fn address(text: &str) -> Result<(Host, NonZeroU16), AddressFault> {
    let (host, port) = match text.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (text, None),
    };
    let host = Host::new(host.as_bytes()).map_err(AddressFault::Host)?;
    let port = match port {
        None => NonZeroU16::new(DEFAULT_PORT).ok_or(AddressFault::Port(PortFault::Zero))?,
        Some(digits) => number(digits).map_err(AddressFault::Port)?,
    };
    Ok((host, port))
}

/// Reads a port of decimal digits alone.
fn number(digits: &str) -> Result<NonZeroU16, PortFault> {
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(PortFault::Digits);
    }
    // The digits hold no sign, so a failed parse means a number past the port range.
    let value: u16 = digits.parse().map_err(|_| PortFault::Large)?;
    NonZeroU16::new(value).ok_or(PortFault::Zero)
}

/// Writes the broker as one record and returns its length.
///
/// # Errors
///
/// Returns [`RecordFault::Room`] when the output is shorter than the record.
pub fn encode(broker: &Broker, out: &mut [u8]) -> Result<usize, RecordFault> {
    record::write(out, MAGIC, FORMAT, |writer| {
        writer.byte(broker.host.length);
        writer.bytes(broker.host.bytes());
        writer.bytes(&broker.port.get().to_le_bytes());
        match (&broker.user, &broker.password) {
            (None, _) => writer.byte(ANONYMOUS),
            (Some(user), None) => {
                writer.byte(USER);
                writer.byte(user.length);
                writer.bytes(user.bytes());
            }
            (Some(user), Some(password)) => {
                writer.byte(LOGIN);
                writer.byte(user.length);
                writer.bytes(user.bytes());
                writer.byte(password.length);
                writer.bytes(password.bytes());
            }
        }
    })
}

/// Reads one broker record through the constructors of its fields.
///
/// # Errors
///
/// Returns the first fault of the envelope, then of the fields in record order.
/// A length outside its rule gives [`RecordFault::Capacity`], a character or a label outside its rule gives [`RecordFault::Text`], and port zero gives [`RecordFault::Usage`].
pub fn decode(bytes: &[u8]) -> Result<Broker, RecordFault> {
    let mut reader = record::open(bytes, MAGIC, FORMAT)?;
    let length = reader.byte()?;
    let host = Host::new(reader.bytes(usize::from(length))?).map_err(host_fault)?;
    let [low, high] = reader.bytes(2)? else {
        return Err(RecordFault::Truncated);
    };
    let port = NonZeroU16::new(u16::from_le_bytes([*low, *high])).ok_or(RecordFault::Usage)?;
    let secret = |reader: &mut record::Reader<'_>| {
        let length = reader.byte()?;
        Secret::new(reader.bytes(usize::from(length))?).map_err(secret_fault)
    };
    let broker = match reader.byte()? {
        ANONYMOUS => Broker::anonymous(host, port),
        USER => Broker::with_user(host, port, secret(&mut reader)?),
        LOGIN => {
            let user = secret(&mut reader)?;
            Broker::with_login(host, port, user, secret(&mut reader)?)
        }
        kind => return Err(RecordFault::Tag(kind)),
    };
    reader.finish()?;
    Ok(broker)
}

const fn host_fault(fault: HostFault) -> RecordFault {
    match fault {
        HostFault::Empty | HostFault::Long => RecordFault::Capacity,
        HostFault::Character | HostFault::Label => RecordFault::Text,
    }
}

const fn secret_fault(fault: SecretFault) -> RecordFault {
    match fault {
        SecretFault::Empty | SecretFault::Long => RecordFault::Capacity,
        SecretFault::Character => RecordFault::Text,
    }
}

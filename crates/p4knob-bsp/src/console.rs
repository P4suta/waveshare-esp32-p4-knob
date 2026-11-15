use core::fmt;

/// The most bytes that one console line holds.
pub const LINE_CAPACITY: usize = 160;
/// The most bytes that a network name holds.
pub const NETWORK_CAPACITY: usize = 32;
/// The fewest bytes that a password of a protected network holds.
pub const SHORTEST_PASSWORD: usize = 8;
/// The most bytes that a password holds.
pub const PASSWORD_CAPACITY: usize = 64;

/// The commands of the console, for a person who typed an unknown one.
pub const HELP: &str = "commands: info, timer, restart, i2c probe, usb status, display probe, card info, audio clock, ota slots, radio init, wifi scan, wifi join NETWORK<TAB>PASSWORD, sntp sync, mqtt URL, bt scan, ble hid, bt hid";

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
/// A line can hold a password, so the debug form shows no byte of it.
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
                None => core::str::from_utf8(&self.bytes[..length]).map_err(|_| LineFault::NotText),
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

/// A console argument that can hold a password, which the debug form hides.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Secret<'a>(&'a str);

impl<'a> Secret<'a> {
    /// Returns the hidden text for the one consumer that needs it.
    #[must_use]
    pub const fn reveal(self) -> &'a str {
        self.0
    }
}

impl fmt::Debug for Secret<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(..)")
    }
}

/// One command of the console.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command<'a> {
    /// A line without text.
    Empty,
    Info,
    Timer,
    Restart,
    BusProbe,
    UsbStatus,
    DisplayProbe,
    CardInfo,
    AudioClock,
    OtaSlots,
    RadioInit,
    WifiScan,
    /// Joins a network, with an empty password for an open one.
    WifiJoin {
        network: &'a str,
        password: Secret<'a>,
    },
    SntpSync,
    /// Connects to a broker, whose address can hold a password.
    Broker(Secret<'a>),
    BluetoothScan,
    LowEnergyHid,
    ClassicHid,
}

/// Why a line is no command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandFault {
    /// No command has this name.
    Unknown,
    /// The network name is empty or longer than a name can be.
    Network,
    /// The password is shorter or longer than a password can be.
    Password,
    /// The broker address is empty.
    Broker,
}

impl<'a> Command<'a> {
    /// Reads one console line.
    ///
    /// # Errors
    ///
    /// Returns a fault that names the part of the line that no command accepts.
    pub fn parse(line: &'a str) -> Result<Self, CommandFault> {
        let line = line.trim_start();
        if let Some(arguments) = line.strip_prefix("wifi join ") {
            let (network, password) = arguments.split_once('\t').unwrap_or((arguments, ""));
            if network.is_empty() || network.len() > NETWORK_CAPACITY {
                return Err(CommandFault::Network);
            }
            if !password.is_empty()
                && !(SHORTEST_PASSWORD..=PASSWORD_CAPACITY).contains(&password.len())
            {
                return Err(CommandFault::Password);
            }
            return Ok(Self::WifiJoin {
                network,
                password: Secret(password),
            });
        }
        if let Some(address) = line.strip_prefix("mqtt ") {
            let address = address.trim();
            return if address.is_empty() {
                Err(CommandFault::Broker)
            } else {
                Ok(Self::Broker(Secret(address)))
            };
        }
        match line.trim_end() {
            "" => Ok(Self::Empty),
            "info" => Ok(Self::Info),
            "timer" => Ok(Self::Timer),
            "restart" => Ok(Self::Restart),
            "i2c probe" => Ok(Self::BusProbe),
            "usb status" => Ok(Self::UsbStatus),
            "display probe" => Ok(Self::DisplayProbe),
            "card info" => Ok(Self::CardInfo),
            "audio clock" => Ok(Self::AudioClock),
            "ota slots" => Ok(Self::OtaSlots),
            "radio init" => Ok(Self::RadioInit),
            "wifi scan" => Ok(Self::WifiScan),
            "sntp sync" => Ok(Self::SntpSync),
            "bt scan" => Ok(Self::BluetoothScan),
            "ble hid" => Ok(Self::LowEnergyHid),
            "bt hid" => Ok(Self::ClassicHid),
            _ => Err(CommandFault::Unknown),
        }
    }
}

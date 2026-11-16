//! The channels to the device: its serial port in raw mode and the local socket of the simulator.

use crate::client::Transport;
use rustix::termios::{self, OptionalActions, SpecialCodeIndex};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    time::Duration,
};

/// The serial port of the device in raw mode.
pub struct Serial {
    port: File,
}

impl Serial {
    /// Opens the port and turns off every translation of the terminal driver.
    ///
    /// # Errors
    ///
    /// Returns the error of the open or of the terminal settings.
    pub fn open(path: &Path) -> io::Result<Self> {
        let port = OpenOptions::new().read(true).write(true).open(path)?;
        let mut settings = termios::tcgetattr(&port)?;
        settings.make_raw();
        // A read returns the bytes that arrived, or nothing after a tenth of a second.
        settings.special_codes[SpecialCodeIndex::VMIN] = 0;
        settings.special_codes[SpecialCodeIndex::VTIME] = 1;
        termios::tcsetattr(&port, OptionalActions::Now, &settings)?;
        Ok(Self { port })
    }
}

impl Transport for Serial {
    fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.port.write_all(bytes)?;
        self.port.flush()
    }

    fn receive(&mut self, buffer: &mut [u8], _wait: Duration) -> io::Result<usize> {
        self.port.read(buffer)
    }
}

/// The local socket of the simulator.
pub struct Socket {
    stream: UnixStream,
}

impl Socket {
    /// Connects to the socket that the simulator listens on.
    ///
    /// # Errors
    ///
    /// Returns the error of the connection.
    pub fn connect(path: &Path) -> io::Result<Self> {
        Ok(Self {
            stream: UnixStream::connect(path)?,
        })
    }
}

impl Transport for Socket {
    fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.stream.write_all(bytes)
    }

    fn receive(&mut self, buffer: &mut [u8], wait: Duration) -> io::Result<usize> {
        self.stream
            .set_read_timeout(Some(wait.max(Duration::from_millis(1))))?;
        match self.stream.read(buffer) {
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Ok(0)
            }
            other => other,
        }
    }
}

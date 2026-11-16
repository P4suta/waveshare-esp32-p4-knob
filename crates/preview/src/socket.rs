//! The local socket that stands in for the serial port of the device in the simulator.

use crate::board::{Bench, Incoming};
use std::{
    fs,
    io::{self, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::Path,
};

/// The socket with the program that holds it, which the simulator passes to the serial fake of a bench.
pub struct SerialSocket {
    listener: UnixListener,
    program: Option<UnixStream>,
    /// How many bytes of the device the program has taken.
    passed: usize,
}

impl SerialSocket {
    /// Listens on a path, and a socket file of an earlier run gives way.
    ///
    /// # Errors
    ///
    /// Returns the error of the bind.
    pub fn bind(path: &Path) -> io::Result<Self> {
        // A socket file of an earlier run blocks the bind, and a missing one needs no removal.
        let _ = fs::remove_file(path);
        let listener = UnixListener::bind(path)?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            program: None,
            passed: 0,
        })
    }

    /// Passes a new program, its bytes, and its departure to the bench, and the bytes of the device to the program.
    ///
    /// A new program hears no byte that the device wrote before it arrived.
    ///
    /// # Errors
    ///
    /// Returns an error when the tasks never go quiet or the program takes no bytes.
    pub fn pass(&mut self, bench: &mut Bench<'_>) -> io::Result<()> {
        if self.program.is_none()
            && let Ok((stream, _)) = self.listener.accept()
        {
            stream.set_nonblocking(true)?;
            self.program = Some(stream);
            self.passed = bench.serial.len();
            bench.host(Incoming::Arrive)?;
        }
        let Some(program) = self.program.as_mut() else {
            return Ok(());
        };
        let mut bytes = [0; 256];
        match program.read(&mut bytes) {
            Ok(0) => return self.leave(bench),
            Ok(count) => {
                bench.host(Incoming::Bytes(
                    bytes.get(..count).unwrap_or_default().to_vec(),
                ))?;
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(_) => return self.leave(bench),
        }
        if let Some(fresh) = bench.serial.get(self.passed..)
            && !fresh.is_empty()
        {
            program.set_nonblocking(false)?;
            program.write_all(fresh)?;
            program.set_nonblocking(true)?;
            self.passed = bench.serial.len();
        }
        Ok(())
    }

    /// Ends the program at a restart of the device, as the USB port of the device leaves the host.
    pub fn drop_program(&mut self) {
        self.program = None;
    }

    fn leave(&mut self, bench: &mut Bench<'_>) -> io::Result<()> {
        self.program = None;
        bench.host(Incoming::Leave)
    }
}

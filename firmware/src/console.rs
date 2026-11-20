//! The text console on the serial side of the plug behind the standard input and output of the framework.

use core::future::pending;
use device_core::console::Reply;
use device_runtime::ports::ConsoleIo;
use embassy_time::Timer;
use std::{
    io::Read,
    sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
    thread,
    time::Duration,
};

/// The stack of the reader thread, which copies bytes from the standard input alone.
const STACK_BYTES: usize = 4_096;
/// The bytes that wait between the reader thread and the port at most, which hold a whole console line.
const QUEUE: usize = 160;
/// The time between two reads of an empty standard input on the reader thread.
///
/// The receive buffer of the serial port holds 128 bytes, which arrive in 11 ms at 115,200 baud.
/// A pasted line of up to 128 bytes keeps every byte for that reason.
const IDLE: Duration = Duration::from_millis(10);
/// The time between two reads of the queue on the thread of the device tasks.
const POLL_MILLISECONDS: u64 = 20;

/// The console behind the standard input and output of the framework, which the first serial port carries.
///
/// A thread of its own reads the standard input, because a read of an empty input returns at once and the device tasks can't wait on it.
/// A console whose thread failed to start reads nothing.
pub struct StdioConsole {
    bytes: Option<Receiver<u8>>,
}

impl StdioConsole {
    /// Starts the reader thread, or a console that reads nothing when the thread fails to start.
    #[must_use]
    pub fn start() -> Self {
        let (typed, bytes) = sync_channel(QUEUE);
        let spawned = thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn(move || copy(&typed));
        match spawned {
            Ok(_) => Self { bytes: Some(bytes) },
            Err(error) => {
                log::warn!("console thread failed to start, so the console reads nothing: {error}");
                Self { bytes: None }
            }
        }
    }
}

/// Copies each byte of the standard input to the port until the port drops.
fn copy(typed: &SyncSender<u8>) {
    let mut input = std::io::stdin();
    let mut byte = [0];
    loop {
        match input.read(&mut byte) {
            Ok(1) => {
                if typed.send(byte[0]).is_err() {
                    return;
                }
            }
            Ok(_) | Err(_) => thread::sleep(IDLE),
        }
    }
}

impl ConsoleIo for StdioConsole {
    async fn read(&mut self, buffer: &mut [u8]) -> usize {
        let Some(bytes) = self.bytes.as_ref() else {
            return pending().await;
        };
        loop {
            let mut count = 0;
            for slot in buffer.iter_mut() {
                match bytes.try_recv() {
                    Ok(byte) => {
                        *slot = byte;
                        count += 1;
                    }
                    Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
                }
            }
            if count > 0 {
                return count;
            }
            Timer::after_millis(POLL_MILLISECONDS).await;
        }
    }

    fn reply(&mut self, reply: &Reply) {
        println!("{reply}");
    }
}

//! The task that reads the text console on the serial side of the plug and replies to each line.

use crate::{
    ports::{ConsoleIo, CredentialsStore},
    state::System,
};
use core::convert::Infallible;
use device_core::{
    console::{Command, LineBuffer, LineFault, Reply},
    wifi::{self, Credentials, RECORD_CAPACITY},
};

/// The bytes that one read of the console takes at most.
const CHUNK: usize = 16;
/// The version of the program, which the reply to `info` names.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Reads the console, keeps or forgets the credentials that a person types, and replies to each line.
///
/// The line buffer wipes each line once the task handled it, so no byte of a typed passphrase stays after its line.
/// A keep or a forget wakes the network task, as one over the host link does, and an empty line gets no reply.
pub async fn console_task(
    system: &System,
    mut console: impl ConsoleIo,
    credentials: &impl CredentialsStore,
    line: &mut LineBuffer,
) -> Infallible {
    let mut chunk = [0; CHUNK];
    loop {
        let count = console.read(&mut chunk).await;
        for &byte in chunk.get(..count).unwrap_or_default() {
            if let Some(Some(reply)) = line.feed(byte, |typed| reply(system, credentials, typed)) {
                console.reply(&reply);
            }
        }
        chunk.fill(0);
    }
}

/// Carries out one typed line and returns the reply, or none for an empty line.
fn reply(
    system: &System,
    credentials: &impl CredentialsStore,
    typed: Result<&str, LineFault>,
) -> Option<Reply> {
    let command = match typed.map(Command::parse) {
        Err(fault) => return Some(Reply::Dropped(fault)),
        Ok(Err(fault)) => return Some(Reply::Refused(fault)),
        Ok(Ok(command)) => command,
    };
    Some(match command {
        Command::Empty => return None,
        Command::Help => Reply::Help,
        Command::Info => Reply::Info {
            version: VERSION,
            slot: system.active.get(),
            link: system.link.get(),
            wifi: system.wifi.get(),
        },
        Command::WifiStatus => Reply::Status(system.wifi.get()),
        Command::WifiJoin(typed) => match keep(credentials, &typed) {
            Ok(()) => {
                system.credentials.signal(());
                Reply::Kept(typed.lengths())
            }
            Err(Refused) => Reply::StoreRefused,
        },
        Command::WifiForget => match credentials.forget() {
            Ok(()) => {
                system.credentials.signal(());
                Reply::Forgotten
            }
            Err(_) => Reply::StoreRefused,
        },
    })
}

/// The store took no record.
struct Refused;

/// Encodes the credentials into their record and hands it to the store, and wipes the record before it returns.
fn keep(credentials: &impl CredentialsStore, typed: &Credentials) -> Result<(), Refused> {
    let mut record = [0; RECORD_CAPACITY];
    let kept = wifi::encode(typed, &mut record)
        .ok()
        .and_then(|length| record.get(..length))
        .ok_or(Refused)
        .and_then(|bytes| credentials.keep(bytes).map_err(|_| Refused));
    record.fill(0);
    kept
}

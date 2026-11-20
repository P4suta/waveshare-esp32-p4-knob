//! The task that answers the messages of a program on the host.

use crate::{
    ports::{ByteLink, CredentialsStore, LinkLost, ProfileStore, Timebase},
    slots::{LinkMemory, Restart, Slots},
    state::System,
};
use device_core::{
    app::Event,
    diagnostics::LinkCounters,
    profile::{self, RECORD_CAPACITY},
    wifi,
};
use embassy_futures::select::{Either, select};
use host_link::{
    frame::{self, Decoder, Feed},
    message::{self, CREDENTIALS_LIMIT, Kind, Message, MessageFault, Refusal, Slot},
};
use pcf85063::Kept;

const _: () = assert!(
    wifi::RECORD_CAPACITY <= CREDENTIALS_LIMIT,
    "a host message has to carry the longest credentials record"
);

/// Changes the counters of the host link that the shared state keeps.
fn tally(system: &System, change: impl FnOnce(&mut LinkCounters)) {
    let mut counters = system.link.get();
    change(&mut counters);
    system.link.set(counters);
}

/// The name that the device gives in its welcome.
const FIRMWARE: &[u8] = concat!("knob ", env!("CARGO_PKG_VERSION")).as_bytes();
/// The bytes that one read of the channel takes at most.
const CHUNK: usize = 64;

/// What the device does with one message.
enum Answer<'r> {
    Nothing,
    Reply(Message<'r>),
    /// Hand the slot to the core, which selects its profile.
    Select(u8),
    /// Hand the output volume of the host, from 0 to 100, to the core task, which shows it.
    Volume(u8),
    /// Hand the wall time of the host to the core, which sets the clock.
    Time {
        seconds: u64,
        offset_minutes: i16,
    },
    /// The store took a profile, so the run ends after the reply.
    Restart(Message<'r>),
}

const fn refused(kind: Kind, reason: Refusal) -> Answer<'static> {
    Answer::Reply(Message::Refused { kind, reason })
}

/// Decides the answer to one message under the slots and the active slot.
///
/// A written record has to pass the profile decoder before the store takes it.
/// A credentials record has to pass the credentials decoder before its store keeps it, and the decoded value stays inside this call.
fn answer<'r>(
    message: Message<'_>,
    slots: Slots<'_>,
    active: u8,
    store: &mut impl ProfileStore,
    credentials: &mut impl CredentialsStore,
    record: &'r mut [u8; RECORD_CAPACITY],
) -> Answer<'r> {
    match message {
        Message::Hello => Answer::Reply(Message::Welcome {
            active: Slot::new(active).unwrap_or(Slot::FIRST),
            filled: slots.filled(),
            firmware: FIRMWARE,
        }),
        Message::Select { slot } => {
            if slots.get(slot.index()).is_some() {
                Answer::Select(slot.index())
            } else {
                refused(Kind::Select, Refusal::Slot)
            }
        }
        Message::Read { slot } => {
            let length = slots
                .get(slot.index())
                .and_then(|profile| profile::encode(profile, record).ok());
            match length.and_then(|length| record.get(..length)) {
                Some(record) => Answer::Reply(Message::Record { slot, record }),
                None => refused(Kind::Read, Refusal::Slot),
            }
        }
        Message::Write {
            slot,
            record: written,
        } => {
            if profile::decode(written).is_err() {
                refused(Kind::Write, Refusal::Record)
            } else if store.save(slot.index(), written).is_err() {
                refused(Kind::Write, Refusal::Store)
            } else {
                Answer::Restart(Message::Written { slot })
            }
        }
        Message::Volume { level, muted } => Answer::Volume(if muted { 0 } else { level.percent() }),
        Message::Time { seconds, offset } => Answer::Time {
            seconds,
            offset_minutes: offset.minutes(),
        },
        Message::Credentials { record: given } => {
            if wifi::decode(given.bytes()).is_err() {
                refused(Kind::Credentials, Refusal::Record)
            } else if credentials.keep(given.bytes()).is_err() {
                refused(Kind::Credentials, Refusal::Store)
            } else {
                Answer::Reply(Message::Kept)
            }
        }
        Message::Forget => {
            if credentials.forget().is_err() {
                refused(Kind::Forget, Refusal::Store)
            } else {
                Answer::Reply(Message::Forgotten)
            }
        }
        Message::Welcome { .. }
        | Message::Record { .. }
        | Message::Action { .. }
        | Message::Written { .. }
        | Message::Refused { .. }
        | Message::Kept
        | Message::Forgotten => refused(message.kind(), Refusal::Unexpected),
    }
}

/// Frames one message and writes it to the program that holds the channel.
async fn send(
    serial: &mut impl ByteLink,
    message: &Message<'_>,
    payload: &mut [u8],
    out: &mut [u8],
) -> Result<(), LinkLost> {
    let Ok(length) = message.encode(payload) else {
        return Ok(());
    };
    let Ok(framed) = frame::encode(payload.get(..length).unwrap_or_default(), out) else {
        return Ok(());
    };
    serial.write(out.get(..framed).unwrap_or_default()).await
}

/// Answers each message of the program on the host and passes each host action of the core to it.
///
/// A departure of the program drops the frame that it began, and a message that finds no program goes nowhere.
/// The run ends once the store took a written profile, even when its confirmation finds no program.
/// A host time reaches the core and the real-time clock with the instant of its arrival.
pub async fn serial_task(
    system: &System,
    time: &impl Timebase,
    mut serial: impl ByteLink,
    mut store: impl ProfileStore,
    mut credentials: impl CredentialsStore,
    slots: Slots<'_>,
    memory: LinkMemory<'_>,
) -> Restart {
    let LinkMemory {
        frame,
        out,
        payload,
        record,
    } = memory;
    let mut decoder = Decoder::new(frame);
    let mut chunk = [0; CHUNK];
    loop {
        let count = match select(serial.read(&mut chunk), system.asks.receive()).await {
            Either::First(Ok(count)) => count,
            Either::First(Err(LinkLost)) => {
                decoder.reset();
                tally(system, |counters| {
                    counters.departures = counters.departures.saturating_add(1);
                });
                continue;
            }
            Either::Second(id) => {
                let _gone = send(&mut serial, &Message::Action { id }, payload, out).await;
                continue;
            }
        };
        for &byte in chunk.get(..count).unwrap_or_default() {
            let bytes = match decoder.feed(byte) {
                Feed::Pending => continue,
                Feed::Fault(_) => {
                    tally(system, |counters| {
                        counters.refused = counters.refused.saturating_add(1);
                    });
                    continue;
                }
                Feed::Frame(bytes) => bytes,
            };
            tally(system, |counters| {
                counters.frames = counters.frames.saturating_add(1);
            });
            let decoded = message::decode(bytes);
            if decoded.is_err() {
                tally(system, |counters| {
                    counters.refused = counters.refused.saturating_add(1);
                });
            }
            let next = match decoded {
                Ok(message) => answer(
                    message,
                    slots,
                    system.active.get(),
                    &mut store,
                    &mut credentials,
                    record,
                ),
                Err(MessageFault::Format(_)) => refused(Kind::Hello, Refusal::Format),
                Err(
                    MessageFault::Empty
                    | MessageFault::Kind(_)
                    | MessageFault::Length { .. }
                    | MessageFault::Field { .. },
                ) => Answer::Nothing,
            };
            match next {
                Answer::Nothing => {}
                Answer::Reply(reply) => {
                    let _gone = send(&mut serial, &reply, payload, out).await;
                }
                Answer::Select(slot) => {
                    // The welcome of a greeting in the same read names the slot before the core takes it.
                    system.active.set(slot);
                    system.selections.signal(slot);
                }
                Answer::Volume(percent) => system.volumes.signal(percent),
                Answer::Time {
                    seconds,
                    offset_minutes,
                } => {
                    let at = time.now();
                    system.clock_writes.signal((
                        Kept {
                            seconds,
                            offset_minutes,
                        },
                        at,
                    ));
                    system
                        .events
                        .send(Event::Time {
                            seconds,
                            offset_minutes,
                            at,
                        })
                        .await;
                }
                Answer::Restart(reply) => {
                    let _gone = send(&mut serial, &reply, payload, out).await;
                    return Restart;
                }
            }
        }
    }
}

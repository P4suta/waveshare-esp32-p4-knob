use device_core::{
    binding::{Action, Layer, Name, Profile, Trigger},
    hid::ConsumerUsage,
    profile::{RECORD_CAPACITY, decode, encode},
    registry::DESK,
    wifi::{self, Credentials, Passphrase, Ssid},
};
use device_preview::board::payload;
use device_preview::{
    bench,
    board::{Bench, Incoming},
};
use host_link::{
    FRAME_CAPACITY, frame,
    message::{Kind, Message, Refusal, Slot},
};
use knobctl::{
    apply::{ApplyFault, apply},
    client::{Client, ClientFault, Transport, Welcome},
};
use std::{collections::VecDeque, io, time::Duration};

/// A channel that answers each send with the next scripted bytes.
struct Scripted {
    replies: VecDeque<Vec<u8>>,
    waiting: Vec<u8>,
}

impl Transport for Scripted {
    fn send(&mut self, _bytes: &[u8]) -> io::Result<()> {
        self.waiting
            .extend(self.replies.pop_front().unwrap_or_default());
        Ok(())
    }

    fn receive(&mut self, buffer: &mut [u8], _wait: Duration) -> io::Result<usize> {
        let count = self.waiting.len().min(buffer.len());
        if let Some(into) = buffer.get_mut(..count) {
            into.copy_from_slice(self.waiting.get(..count).unwrap_or_default());
        }
        self.waiting.drain(..count);
        Ok(count)
    }
}

fn framed(message: &Message<'_>) -> Vec<u8> {
    let mut out = vec![0; FRAME_CAPACITY];
    let length = frame::encode(&payload(message), &mut out).unwrap_or_default();
    out.truncate(length);
    out
}

#[test]
fn a_late_answer_of_an_earlier_request_falls_on_no_later_request() {
    let late = framed(&Message::Record {
        slot: Slot::FIRST,
        record: &[1, 2, 3],
    });
    let welcome = framed(&Message::Welcome {
        active: Slot::FIRST,
        filled: [true, false, false, false],
        firmware: b"knob",
    });
    let mut client = Client::new(Scripted {
        replies: VecDeque::from([Vec::new(), [late, welcome].concat()]),
        waiting: Vec::new(),
    });
    assert_eq!(client.read(0), Err(ClientFault::Silent));
    assert_eq!(
        client.hello(),
        Ok(Welcome {
            active: 0,
            filled: [true, false, false, false],
            firmware: "knob".to_owned(),
        })
    );
}

/// The host board as the channel of the client, which answers within the poll of each send.
struct OnBoard<'b, 'a> {
    bench: &'b mut Bench<'a>,
    read: usize,
}

impl Transport for OnBoard<'_, '_> {
    fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.bench.host(Incoming::Bytes(bytes.to_vec()))
    }

    fn receive(&mut self, buffer: &mut [u8], _wait: Duration) -> io::Result<usize> {
        let fresh = self.bench.serial.get(self.read..).unwrap_or_default();
        let count = fresh.len().min(buffer.len());
        if let (Some(into), Some(from)) = (buffer.get_mut(..count), fresh.get(..count)) {
            into.copy_from_slice(from);
        }
        self.read += count;
        Ok(count)
    }
}

fn label(text: &str) -> Name {
    Name::new(text).unwrap_or_else(|| unreachable!("the test names are valid"))
}

fn second() -> Profile {
    let layer =
        Layer::new(label("Second")).bind(Trigger::Clockwise, Action::Consumer(ConsumerUsage::MUTE));
    Profile::new(label("Second"), &[layer], &[], 0)
        .unwrap_or_else(|fault| unreachable!("the second profile is valid: {fault:?}"))
}

fn record_of(profile: &Profile) -> Vec<u8> {
    let mut record = vec![0; RECORD_CAPACITY];
    let length = encode(profile, &mut record).unwrap_or_default();
    record.truncate(length);
    record
}

#[test]
fn the_client_greets_selects_reads_and_writes_through_the_tasks() -> io::Result<()> {
    bench!(rig, bench, DESK, |rig| rig.profiles.put(1, &second()));
    bench.host(Incoming::Arrive)?;
    let mut client = Client::new(OnBoard {
        bench: &mut bench,
        read: 0,
    });
    assert_eq!(
        client.hello(),
        Ok(Welcome {
            active: 0,
            filled: [true, true, false, false],
            firmware: concat!("knob ", env!("CARGO_PKG_VERSION")).to_owned(),
        })
    );
    assert_eq!(client.select(1), Ok(()));
    assert_eq!(client.select(3), Err(ClientFault::Refused(Refusal::Slot)));
    assert_eq!(client.select(4), Err(ClientFault::Slot(4)));
    let read = client.read(0);
    assert_eq!(read.as_deref().map(decode), Ok(Ok(DESK)));
    assert_eq!(client.read(2), Err(ClientFault::Refused(Refusal::Slot)));
    let mut damaged = record_of(&second());
    if let Some(byte) = damaged.get_mut(10) {
        *byte ^= 0xFF;
    }
    assert_eq!(
        client.write(2, &damaged),
        Err(ClientFault::Refused(Refusal::Record))
    );
    assert_eq!(client.write(2, &record_of(&second())), Ok(()));
    drop(client);
    assert!(bench.restarted());
    assert_eq!(rig.profiles.record(2), Some(record_of(&second())));
    Ok(())
}

/// A network name that exists in these tests alone.
const NETWORK: &[u8] = b"synthetic-net";
/// A passphrase that exists in these tests alone.
const PASSPHRASE: &[u8] = b"synthetic horse 9!";

fn protected() -> Credentials {
    let ssid = Ssid::new(NETWORK)
        .unwrap_or_else(|fault| unreachable!("the test name is valid: {fault:?}"));
    let passphrase = Passphrase::new(PASSPHRASE)
        .unwrap_or_else(|fault| unreachable!("the test passphrase is valid: {fault:?}"));
    Credentials::protected(ssid, passphrase)
}

fn credentials_record(credentials: &Credentials) -> Vec<u8> {
    let mut record = vec![0; wifi::RECORD_CAPACITY];
    let length = wifi::encode(credentials, &mut record).unwrap_or_default();
    record.truncate(length);
    record
}

#[test]
fn the_client_hands_credentials_to_the_tasks_and_asks_them_to_forget() -> io::Result<()> {
    bench!(rig, bench, DESK);
    bench.host(Incoming::Arrive)?;
    let mut client = Client::new(OnBoard {
        bench: &mut bench,
        read: 0,
    });
    assert_eq!(client.keep_credentials(&protected()), Ok(()));
    assert_eq!(
        rig.credentials.record(),
        Some(credentials_record(&protected()))
    );
    assert_eq!(client.forget_credentials(), Ok(()));
    assert_eq!(rig.credentials.record(), None);
    rig.credentials.break_writes(true);
    assert_eq!(
        client.keep_credentials(&protected()),
        Err(ClientFault::Refused(Refusal::Store))
    );
    assert_eq!(
        client.forget_credentials(),
        Err(ClientFault::Refused(Refusal::Store))
    );
    Ok(())
}

#[test]
fn a_credentials_request_takes_its_own_answer_or_refusal_alone() {
    let refused = scripted(Vec::from([framed(&Message::Refused {
        kind: Kind::Credentials,
        reason: Refusal::Record,
    })]));
    let mut client = refused;
    assert_eq!(
        client.keep_credentials(&protected()),
        Err(ClientFault::Refused(Refusal::Record))
    );
    for (reply, keeps) in [
        (framed(&Message::Forgotten), true),
        (
            framed(&Message::Refused {
                kind: Kind::Forget,
                reason: Refusal::Store,
            }),
            true,
        ),
        (framed(&Message::Kept), false),
        (
            framed(&Message::Refused {
                kind: Kind::Credentials,
                reason: Refusal::Store,
            }),
            false,
        ),
    ] {
        let mut client = scripted(Vec::from([reply]));
        let answered = if keeps {
            client.keep_credentials(&protected())
        } else {
            client.forget_credentials()
        };
        assert_eq!(
            answered,
            Err(ClientFault::Silent),
            "an answer of another request"
        );
    }
}

#[test]
fn a_client_without_a_program_on_the_device_side_gets_no_answer() -> io::Result<()> {
    bench!(rig, bench, DESK);
    let mut client = Client::new(OnBoard {
        bench: &mut bench,
        read: 0,
    });
    assert_eq!(client.hello(), Err(ClientFault::Silent));
    Ok(())
}

fn scripted(replies: Vec<Vec<u8>>) -> Client<Scripted> {
    Client::new(Scripted {
        replies: VecDeque::from(replies),
        waiting: Vec::new(),
    })
}

fn returned_with(record: &[u8]) -> Client<Scripted> {
    let read = framed(&Message::Record {
        slot: Slot::new(1).unwrap_or(Slot::FIRST),
        record,
    });
    let welcome = framed(&Message::Welcome {
        active: Slot::FIRST,
        filled: [true, true, false, false],
        firmware: b"knob",
    });
    scripted(Vec::from([read, welcome]))
}

#[test]
fn an_apply_without_a_confirmation_reads_the_slot_back_after_the_restart() {
    let record = [7, 7, 7];
    let silent = scripted(Vec::from([Vec::new()]));
    let applied = apply(silent, 1, &record, || Some(returned_with(&record)));
    assert_eq!(
        applied,
        Ok(Welcome {
            active: 0,
            filled: [true, true, false, false],
            firmware: "knob".to_owned(),
        })
    );
    let silent = scripted(Vec::from([Vec::new()]));
    assert_eq!(
        apply(silent, 1, &record, || Some(returned_with(&[9, 9]))),
        Err(ApplyFault::Mismatch(1)),
        "another record in the slot"
    );
    let silent = scripted(Vec::from([Vec::new()]));
    assert_eq!(
        apply(silent, 1, &record, || None),
        Err(ApplyFault::Gone),
        "a device that never returns"
    );
}

#[test]
fn a_refused_apply_never_waits_for_a_restart() {
    let refused = scripted(Vec::from([framed(&Message::Refused {
        kind: host_link::message::Kind::Write,
        reason: Refusal::Record,
    })]));
    let mut reopened = false;
    assert_eq!(
        apply(refused, 1, &[1], || {
            reopened = true;
            None
        }),
        Err(ApplyFault::Client(ClientFault::Refused(Refusal::Record)))
    );
    assert!(!reopened);
}

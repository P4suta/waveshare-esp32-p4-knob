use host_link::message::{
    FORMAT, Kind, Level, Message, MessageFault, Offset, PAYLOAD_CAPACITY, RECORD_LIMIT, Refusal,
    Slot, decode,
};

fn slot(index: u8) -> Slot {
    Slot::new(index).unwrap_or(Slot::FIRST)
}

fn encoded(message: &Message<'_>) -> Vec<u8> {
    let mut out = vec![0; PAYLOAD_CAPACITY];
    let length = message.encode(&mut out).unwrap_or_default();
    out.truncate(length);
    out
}

#[test]
fn every_message_kind_decodes_to_what_it_encoded() {
    let record = [0x50, 0x34, 0x4B, 0x50, 0x01, 0x00, 0x7F];
    let messages = [
        Message::Hello,
        Message::Select { slot: slot(3) },
        Message::Write {
            slot: slot(1),
            record: &record,
        },
        Message::Read { slot: slot(2) },
        Message::Volume {
            level: Level::new(73).unwrap_or(Level::SILENT),
            muted: true,
        },
        Message::Time {
            seconds: 1_794_787_200,
            offset: Offset::new(540).unwrap_or(Offset::UTC),
        },
        Message::Welcome {
            active: slot(0),
            filled: [true, true, false, true],
            firmware: b"knob 0.1.0 radio-a",
        },
        Message::Record {
            slot: slot(3),
            record: &record,
        },
        Message::Action { id: 0xBEEF },
        Message::Written { slot: slot(2) },
        Message::Refused {
            kind: Kind::Write,
            reason: Refusal::Record,
        },
    ];
    for message in messages {
        let bytes = encoded(&message);
        assert_eq!(bytes.first(), Some(&FORMAT), "{message:?}");
        assert_eq!(decode(&bytes), Ok(message), "{message:?}");
    }
}

#[test]
fn the_layouts_put_each_field_in_its_place() {
    assert_eq!(encoded(&Message::Hello), [FORMAT, 0x01]);
    assert_eq!(
        encoded(&Message::Select { slot: slot(3) }),
        [FORMAT, 0x02, 3]
    );
    assert_eq!(
        encoded(&Message::Volume {
            level: Level::new(100).unwrap_or(Level::SILENT),
            muted: false
        }),
        [FORMAT, 0x05, 100, 0]
    );
    assert_eq!(
        encoded(&Message::Time {
            seconds: 0x0102_0304_0506_0708,
            offset: Offset::new(-60).unwrap_or(Offset::UTC)
        }),
        [FORMAT, 0x06, 8, 7, 6, 5, 4, 3, 2, 1, 0xC4, 0xFF]
    );
    assert_eq!(
        encoded(&Message::Action { id: 0x1234 }),
        [FORMAT, 0x83, 0x34, 0x12]
    );
}

#[test]
fn a_foreign_format_an_unknown_kind_or_a_short_payload_is_refused() {
    assert_eq!(decode(&[]), Err(MessageFault::Empty));
    assert_eq!(decode(&[FORMAT]), Err(MessageFault::Empty));
    assert_eq!(decode(&[2, 0x01]), Err(MessageFault::Format(2)));
    assert_eq!(decode(&[FORMAT, 0x7E]), Err(MessageFault::Kind(0x7E)));
}

#[test]
fn a_payload_of_the_wrong_length_is_refused() {
    let cases: [&[u8]; 9] = [
        &[FORMAT, 0x01, 0],
        &[FORMAT, 0x02],
        &[FORMAT, 0x02, 0, 0],
        &[FORMAT, 0x03, 0],
        &[FORMAT, 0x05, 50],
        &[FORMAT, 0x06, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        &[FORMAT, 0x83, 0x34],
        &[FORMAT, 0x84],
        &[FORMAT, 0x85, 0x03],
    ];
    for bytes in cases {
        assert_eq!(
            decode(bytes),
            Err(MessageFault::Length {
                kind: bytes.get(1).copied().unwrap_or_default()
            }),
            "{bytes:02x?}"
        );
    }
    let long = [Vec::from([FORMAT, 0x03, 0]), vec![0x11; RECORD_LIMIT + 1]].concat();
    assert_eq!(decode(&long), Err(MessageFault::Length { kind: 0x03 }));
}

#[test]
fn a_field_outside_its_range_is_refused() {
    let cases: [&[u8]; 8] = [
        &[FORMAT, 0x02, 4],
        &[FORMAT, 0x04, 0xFF],
        &[FORMAT, 0x05, 101, 0],
        &[FORMAT, 0x05, 50, 2],
        &[FORMAT, 0x06, 0, 0, 0, 0, 0, 0, 0, 0, 0x49, 0x03],
        &[FORMAT, 0x81, 0, 0b1_0000],
        &[FORMAT, 0x85, 0x03, 0],
        &[FORMAT, 0x85, 0x7E, 1],
    ];
    for bytes in cases {
        assert_eq!(
            decode(bytes),
            Err(MessageFault::Field {
                kind: bytes.get(1).copied().unwrap_or_default()
            }),
            "{bytes:02x?}"
        );
    }
    let long_name = [Vec::from([FORMAT, 0x81, 0, 0]), vec![b'k'; 33]].concat();
    assert_eq!(decode(&long_name), Err(MessageFault::Length { kind: 0x81 }));
}

#[test]
fn the_slot_and_level_types_refuse_values_outside_their_range() {
    assert!(Slot::new(4).is_none());
    assert_eq!(Slot::new(3).map(Slot::index), Some(3));
    assert!(Level::new(101).is_none());
    assert_eq!(Level::new(100).map(Level::percent), Some(100));
    assert!(Offset::new(841).is_none());
    assert!(Offset::new(-721).is_none());
    assert_eq!(Offset::new(-720).map(Offset::minutes), Some(-720));
    for code in 0..=u8::MAX {
        if let Some(kind) = Kind::from_code(code) {
            assert_eq!(kind.code(), code);
        }
    }
}

#[test]
fn an_output_without_room_refuses_the_encoding() {
    let record = [0x11; 16];
    let mut out = [0; 8];
    assert_eq!(
        Message::Write {
            slot: slot(0),
            record: &record
        }
        .encode(&mut out),
        Err(host_link::Room)
    );
    assert_eq!(
        Message::Write {
            slot: slot(0),
            record: &[]
        }
        .encode(&mut [0; 8]),
        Err(host_link::Room),
        "an empty record has no layout"
    );
}

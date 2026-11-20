use host_link::{
    FRAME_CAPACITY, frame,
    message::{
        CHUNK_LIMIT, CREDENTIALS_LIMIT, CredentialsRecord, FORMAT, ImageChunk, Kind, Level,
        Message, MessageFault, Offset, PAYLOAD_CAPACITY, RECORD_LIMIT, Refusal, Slot, decode,
    },
};

/// A passphrase that exists in these tests alone.
const PASSPHRASE: &[u8] = b"synthetic horse 9!";

fn slot(index: u8) -> Slot {
    Slot::new(index).unwrap_or(Slot::FIRST)
}

/// Bytes in the place of a credentials record, which hold the synthetic passphrase as a record holds it.
fn credentials_bytes() -> Vec<u8> {
    let parts: [&[u8]; 3] = [
        b"P4KW\x01\x22\x00\x0dsynthetic-net\x01\x12",
        PASSPHRASE,
        &[0; 4],
    ];
    parts.concat()
}

fn credentials(bytes: &[u8]) -> CredentialsRecord<'_> {
    CredentialsRecord::new(bytes).unwrap_or_else(|| unreachable!("test records fit the limit"))
}

fn chunk(bytes: &[u8]) -> ImageChunk<'_> {
    ImageChunk::new(bytes).unwrap_or_else(|| unreachable!("test chunks fit the limit"))
}

/// The kinds that this format holds, in the order of their codes.
const KINDS: [Kind; 21] = [
    Kind::Hello,
    Kind::Select,
    Kind::Write,
    Kind::Read,
    Kind::Volume,
    Kind::Time,
    Kind::Credentials,
    Kind::Forget,
    Kind::Update,
    Kind::Chunk,
    Kind::Finish,
    Kind::Welcome,
    Kind::Record,
    Kind::Action,
    Kind::Written,
    Kind::Refused,
    Kind::Kept,
    Kind::Forgotten,
    Kind::Opened,
    Kind::Taken,
    Kind::Updated,
];

fn encoded(message: &Message<'_>) -> Vec<u8> {
    let mut out = vec![0; PAYLOAD_CAPACITY];
    let length = message.encode(&mut out).unwrap_or_default();
    out.truncate(length);
    out
}

#[test]
fn every_message_kind_decodes_to_what_it_encoded() {
    let record = [0x50, 0x34, 0x4B, 0x50, 0x01, 0x00, 0x7F];
    let held = credentials_bytes();
    let longest = [0x5A; CHUNK_LIMIT];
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
        Message::Credentials {
            record: credentials(&held),
        },
        Message::Credentials {
            record: credentials(&[]),
        },
        Message::Forget,
        Message::Kept,
        Message::Forgotten,
        Message::Refused {
            kind: Kind::Credentials,
            reason: Refusal::Record,
        },
        Message::Refused {
            kind: Kind::Forget,
            reason: Refusal::Store,
        },
        Message::Update {
            length: 0x00C0_0000,
        },
        Message::Chunk {
            offset: 0,
            bytes: chunk(&[0xE9]),
        },
        Message::Chunk {
            offset: u32::MAX,
            bytes: chunk(&longest),
        },
        Message::Finish,
        Message::Opened,
        Message::Taken { end: 2045 },
        Message::Updated,
        Message::Refused {
            kind: Kind::Update,
            reason: Refusal::Length,
        },
        Message::Refused {
            kind: Kind::Chunk,
            reason: Refusal::Image,
        },
        Message::Refused {
            kind: Kind::Chunk,
            reason: Refusal::Order,
        },
        Message::Refused {
            kind: Kind::Finish,
            reason: Refusal::Closed,
        },
    ];
    for message in messages {
        let bytes = encoded(&message);
        assert_eq!(bytes.first(), Some(&FORMAT), "{message:?}");
        assert_eq!(decode(&bytes), Ok(message), "{message:?}");
    }
}

#[test]
fn each_kind_has_a_code_of_its_own() {
    for kind in KINDS {
        assert_eq!(Kind::from_code(kind.code()), Some(kind), "{kind:?}");
    }
    let codes: Vec<u8> = KINDS.iter().map(|kind| kind.code()).collect();
    assert_eq!(
        codes,
        [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x81, 0x82, 0x83,
            0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8A
        ]
    );
}

#[test]
fn an_image_chunk_carries_1_to_2045_bytes_and_fills_the_longest_message_at_its_limit() {
    assert_eq!(CHUNK_LIMIT, 2045);
    assert!(ImageChunk::new(&[]).is_none());
    assert!(ImageChunk::new(&[0x5A; CHUNK_LIMIT + 1]).is_none());
    let longest = [0x5A; CHUNK_LIMIT];
    let message = Message::Chunk {
        offset: 0x0102_0304,
        bytes: chunk(&longest),
    };
    let payload = encoded(&message);
    assert_eq!(payload.len(), PAYLOAD_CAPACITY);
    let mut out = vec![0; FRAME_CAPACITY];
    assert!(frame::encode(&payload, &mut out).is_ok());
    let Ok(Message::Chunk { offset, bytes }) = decode(&payload) else {
        unreachable!("the payload holds a chunk");
    };
    assert_eq!((offset, bytes.bytes()), (0x0102_0304, &longest[..]));
    let long = [
        Vec::from([FORMAT, 0x0A, 0, 0, 0, 0]),
        vec![0x5A; CHUNK_LIMIT + 1],
    ]
    .concat();
    assert_eq!(decode(&long), Err(MessageFault::Length { kind: 0x0A }));
    let shown = format!("{:?}", chunk(&[0xE9, 0x08, 0x02]));
    assert!(shown.contains("length: 3"), "{shown}");
    assert!(!shown.contains("233"), "{shown}");
}

#[test]
fn a_credentials_message_carries_a_record_of_up_to_128_bytes_as_given() {
    assert!(CredentialsRecord::new(&[0x11; CREDENTIALS_LIMIT + 1]).is_none());
    let longest = [0x11; CREDENTIALS_LIMIT];
    let records: [&[u8]; 3] = [&[], b"P4KW", &longest];
    for bytes in records {
        let message = Message::Credentials {
            record: credentials(bytes),
        };
        let payload = encoded(&message);
        assert_eq!(payload, [&[FORMAT, 0x07][..], bytes].concat());
        let Ok(Message::Credentials { record }) = decode(&payload) else {
            unreachable!("the payload holds a credentials message");
        };
        assert_eq!(record.bytes(), bytes);
    }
    let long = [Vec::from([FORMAT, 0x07]), vec![0x11; CREDENTIALS_LIMIT + 1]].concat();
    assert_eq!(decode(&long), Err(MessageFault::Length { kind: 0x07 }));
}

/// The decimal list that a derived debug form of the bytes would show.
fn decimal(bytes: &[u8]) -> String {
    let numbers: Vec<String> = bytes.iter().map(u8::to_string).collect();
    numbers.join(", ")
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn the_debug_form_of_a_credentials_message_shows_the_length_of_its_record_alone() {
    let held = credentials_bytes();
    let message = Message::Credentials {
        record: credentials(&held),
    };
    let shown = format!("{message:?} {:?}", credentials(&held));
    let text = String::from_utf8_lossy(PASSPHRASE);
    for secret in [
        text.to_string(),
        hexadecimal(PASSPHRASE),
        decimal(PASSPHRASE),
    ] {
        assert!(!shown.contains(&secret), "{shown}");
    }
    assert!(
        shown.contains(&format!("length: {}", held.len())),
        "{shown}"
    );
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
    assert_eq!(
        encoded(&Message::Credentials {
            record: credentials(&[0x50, 0x34])
        }),
        [FORMAT, 0x07, 0x50, 0x34]
    );
    assert_eq!(encoded(&Message::Forget), [FORMAT, 0x08]);
    assert_eq!(encoded(&Message::Kept), [FORMAT, 0x86]);
    assert_eq!(encoded(&Message::Forgotten), [FORMAT, 0x87]);
    assert_eq!(
        encoded(&Message::Update {
            length: 0x0403_0201
        }),
        [FORMAT, 0x09, 1, 2, 3, 4]
    );
    assert_eq!(
        encoded(&Message::Chunk {
            offset: 0x0A0B_0C0D,
            bytes: chunk(&[0xE9, 0x08])
        }),
        [FORMAT, 0x0A, 0x0D, 0x0C, 0x0B, 0x0A, 0xE9, 0x08]
    );
    assert_eq!(encoded(&Message::Finish), [FORMAT, 0x0B]);
    assert_eq!(encoded(&Message::Opened), [FORMAT, 0x88]);
    assert_eq!(
        encoded(&Message::Taken { end: 2045 }),
        [FORMAT, 0x89, 0xFD, 0x07, 0, 0]
    );
    assert_eq!(encoded(&Message::Updated), [FORMAT, 0x8A]);
    let refusals = [
        (Refusal::Image, 6),
        (Refusal::Order, 7),
        (Refusal::Length, 8),
        (Refusal::Closed, 9),
    ];
    for (reason, code) in refusals {
        assert_eq!(
            encoded(&Message::Refused {
                kind: Kind::Chunk,
                reason
            }),
            [FORMAT, 0x85, 0x0A, code]
        );
    }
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
    let cases: [&[u8]; 21] = [
        &[FORMAT, 0x01, 0],
        &[FORMAT, 0x02],
        &[FORMAT, 0x02, 0, 0],
        &[FORMAT, 0x03, 0],
        &[FORMAT, 0x05, 50],
        &[FORMAT, 0x06, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        &[FORMAT, 0x08, 0],
        &[FORMAT, 0x09, 0, 0, 0],
        &[FORMAT, 0x09, 0, 0, 0, 0, 0],
        &[FORMAT, 0x0A, 0, 0, 0],
        &[FORMAT, 0x0A, 0, 0, 0, 0],
        &[FORMAT, 0x0B, 0],
        &[FORMAT, 0x83, 0x34],
        &[FORMAT, 0x84],
        &[FORMAT, 0x85, 0x03],
        &[FORMAT, 0x86, 0],
        &[FORMAT, 0x87, 0],
        &[FORMAT, 0x88, 0],
        &[FORMAT, 0x89, 0, 0, 0],
        &[FORMAT, 0x89, 0, 0, 0, 0, 0],
        &[FORMAT, 0x8A, 0],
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
    let cases: [&[u8]; 10] = [
        &[FORMAT, 0x02, 4],
        &[FORMAT, 0x04, 0xFF],
        &[FORMAT, 0x05, 101, 0],
        &[FORMAT, 0x05, 50, 2],
        &[FORMAT, 0x06, 0, 0, 0, 0, 0, 0, 0, 0, 0x49, 0x03],
        &[FORMAT, 0x81, 0, 0b1_0000],
        &[FORMAT, 0x85, 0x03, 0],
        &[FORMAT, 0x85, 0x7E, 1],
        &[FORMAT, 0x85, 0x0A, 10],
        &[FORMAT, 0x85, 0x0C, 6],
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
    let longest = [0x11; CREDENTIALS_LIMIT];
    let message = Message::Credentials {
        record: credentials(&longest),
    };
    assert_eq!(
        message.encode(&mut [0; CREDENTIALS_LIMIT + 1]),
        Err(host_link::Room)
    );
    assert_eq!(
        message.encode(&mut [0; CREDENTIALS_LIMIT + 2]),
        Ok(CREDENTIALS_LIMIT + 2)
    );
}

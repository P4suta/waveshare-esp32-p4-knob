#![no_main]

use host_link::{
    FRAME_CAPACITY,
    frame::{self, Decoder, Feed},
    message::{
        self, BROKER_LIMIT, BrokerRecord, DIAL_LABEL_LIMIT, DialLabel, GAUGE_LABEL_LIMIT,
        GAUGES_LIMIT, Gauge, GaugeList, Level, Message, PAYLOAD_CAPACITY,
    },
};
use libfuzzer_sys::fuzz_target;

/// Feeds a stream to a frame decoder and checks each message of each frame.
///
/// A message encodes back to a payload that decodes to the same message and frames to the same payload.
fn stream(bytes: &[u8]) {
    let mut buffer = [0; FRAME_CAPACITY];
    let mut decoder = Decoder::new(&mut buffer);
    for &byte in bytes {
        let Feed::Frame(payload) = decoder.feed(byte) else {
            continue;
        };
        let Ok(decoded) = message::decode(payload) else {
            continue;
        };
        let mut encoded = [0; PAYLOAD_CAPACITY];
        let Ok(length) = decoded.encode(&mut encoded) else {
            panic!("a decoded message has to fit a payload");
        };
        assert_eq!(message::decode(&encoded[..length]), Ok(decoded));
        let mut framed = [0; FRAME_CAPACITY];
        let Ok(frame_length) = frame::encode(&encoded[..length], &mut framed) else {
            panic!("a payload has to fit a frame");
        };
        let mut again = [0; FRAME_CAPACITY];
        let mut fresh = Decoder::new(&mut again);
        let mut taken = 0;
        for &framed_byte in &framed[..frame_length] {
            if let Feed::Frame(payload) = fresh.feed(framed_byte) {
                assert_eq!(message::decode(payload), Ok(decoded));
                taken += 1;
            }
        }
        assert_eq!(taken, 1);
    }
}

/// Frames one message and feeds the frame to the checks of a stream.
fn framed(message: &Message<'_>) {
    let mut payload = [0; PAYLOAD_CAPACITY];
    let Ok(length) = message.encode(&mut payload) else {
        panic!("a built message has to fit a payload");
    };
    let mut framed = [0; FRAME_CAPACITY];
    let Ok(frame_length) = frame::encode(&payload[..length], &mut framed) else {
        panic!("a payload has to fit a frame");
    };
    stream(&framed[..frame_length]);
}

/// Builds a dial, a value, a turn, a tap, a gauge list, and a broker record from the input, so each layout meets its decoder whole.
///
/// The first six bytes give the bounds and the value, and the following bytes give the labels, the percentages, and the counts.
fn built(bytes: &[u8]) {
    let byte = |at: usize| bytes.get(at).copied().unwrap_or(0);
    let word = |at: usize| i16::from_le_bytes([byte(at), byte(at + 1)]);
    let rest = bytes.get(6..).unwrap_or_default();
    let label = &rest[..rest.len().min(DIAL_LABEL_LIMIT)];
    if let Some(label) = DialLabel::new(label) {
        framed(&Message::Dial {
            lowest: word(0),
            highest: word(2),
            value: word(4),
            label,
        });
    }
    for message in [
        Message::Set { value: word(0) },
        Message::Turned {
            clockwise: byte(2) % 2 == 1,
            value: word(4),
        },
        Message::Tapped { value: word(2) },
    ] {
        framed(&message);
    }
    let mut gauges = Vec::new();
    let mut place = rest;
    while gauges.len() < GAUGES_LIMIT {
        let Some((&head, after)) = place.split_first() else {
            break;
        };
        let length = 1 + usize::from(head) % GAUGE_LABEL_LIMIT;
        let Some((label, after)) = after.split_at_checked(length) else {
            break;
        };
        let Some(percent) = Level::new(head % 101) else {
            break;
        };
        gauges.push(Gauge { label, percent });
        place = after;
    }
    let mut out = [0; 1 + GAUGES_LIMIT * (2 + GAUGE_LABEL_LIMIT)];
    if let Some(gauges) = GaugeList::write(&gauges, &mut out) {
        framed(&Message::Gauges { gauges });
    }
    if let Some(record) = BrokerRecord::new(&bytes[..bytes.len().min(BROKER_LIMIT)]) {
        framed(&Message::Broker { record });
    }
    framed(&Message::ForgetBroker);
}

// No raw stream stops the decoder, an input framed as one payload reaches the message decoder, and the built messages reach each strict layout.
fuzz_target!(|bytes: &[u8]| {
    stream(bytes);
    let payload = &bytes[..bytes.len().min(PAYLOAD_CAPACITY)];
    let mut framed = [0; FRAME_CAPACITY];
    if let Ok(length) = frame::encode(payload, &mut framed) {
        stream(&framed[..length]);
    }
    built(bytes);
});

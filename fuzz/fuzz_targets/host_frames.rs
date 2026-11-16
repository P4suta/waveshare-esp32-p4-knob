#![no_main]

use host_link::{
    FRAME_CAPACITY,
    frame::{self, Decoder, Feed},
    message::{self, PAYLOAD_CAPACITY},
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

// No raw stream stops the decoder, and an input framed as one payload reaches the message decoder.
fuzz_target!(|bytes: &[u8]| {
    stream(bytes);
    let payload = &bytes[..bytes.len().min(PAYLOAD_CAPACITY)];
    let mut framed = [0; FRAME_CAPACITY];
    if let Ok(length) = frame::encode(payload, &mut framed) {
        stream(&framed[..length]);
    }
});

#![no_main]

use device_core::{
    profile::{FORMAT, MAGIC, RECORD_CAPACITY, decode, encode},
    record::{CHECKSUM_BYTES, HEADER_BYTES, crc32},
    registry::DESK,
};
use libfuzzer_sys::fuzz_target;

/// An accepted profile record encodes back to its own bytes.
fn check(bytes: &[u8]) {
    if let Ok(profile) = decode(bytes) {
        let mut record = [0; RECORD_CAPACITY];
        assert_eq!(encode(&profile, &mut record), Ok(bytes.len()));
        assert_eq!(&record[..bytes.len()], bytes);
    }
}

/// The input as the body of a record with a valid envelope, so the fields reach their checks.
fn sealed(body: &[u8]) -> Vec<u8> {
    let body = &body[..body.len().min(usize::from(u16::MAX))];
    let mut record = Vec::from(MAGIC);
    record.push(FORMAT);
    record.extend(u16::try_from(body.len()).unwrap_or(u16::MAX).to_le_bytes());
    record.extend(body);
    let check = crc32(&record[MAGIC.len()..]);
    record.extend(check.to_le_bytes());
    record
}

/// The body of the built-in desk profile with the input applied as edits, so the decoder meets valid records and their near variants.
///
/// Each four bytes of the input name a position, an operation, and a value: an overwrite, an insertion, or a removal.
fn edited(input: &[u8]) -> Vec<u8> {
    let mut record = [0; RECORD_CAPACITY];
    let Ok(length) = encode(&DESK, &mut record) else {
        panic!("the desk profile has to fit a record");
    };
    let mut body = Vec::from(&record[HEADER_BYTES..length - CHECKSUM_BYTES]);
    for edit in input.chunks_exact(4) {
        let &[low, high, operation, value] = edit else {
            continue;
        };
        let at = usize::from(u16::from_le_bytes([low, high]));
        match operation % 3 {
            0 => {
                let place = at % body.len().max(1);
                if let Some(byte) = body.get_mut(place) {
                    *byte = value;
                }
            }
            1 => body.insert(at % (body.len() + 1), value),
            _ => {
                if !body.is_empty() {
                    body.remove(at % body.len());
                }
            }
        }
    }
    body
}

// No raw input, no input under a valid envelope, and no edit of a valid body stops the decoder.
fuzz_target!(|bytes: &[u8]| {
    check(bytes);
    check(&sealed(bytes));
    check(&sealed(&edited(bytes)));
});

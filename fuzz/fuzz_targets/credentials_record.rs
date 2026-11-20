#![no_main]

use device_core::{
    record::crc32,
    wifi::{FORMAT, MAGIC, RECORD_CAPACITY, decode, encode},
};
use libfuzzer_sys::fuzz_target;

/// An accepted record encodes back to its own bytes.
fn check(bytes: &[u8]) {
    if let Ok(credentials) = decode(bytes) {
        let mut record = [0; RECORD_CAPACITY];
        assert_eq!(encode(&credentials, &mut record), Ok(bytes.len()));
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

// No raw input and no input under a valid envelope stops the decoder.
fuzz_target!(|bytes: &[u8]| {
    check(bytes);
    check(&sealed(bytes));
});

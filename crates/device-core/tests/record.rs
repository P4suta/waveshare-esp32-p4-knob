use device_core::record::crc32;

#[test]
fn the_checksum_matches_the_published_check_values() {
    assert_eq!(crc32(b""), 0x0000_0000);
    assert_eq!(crc32(b"a"), 0xE8B7_BE43);
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(
        crc32(b"The quick brown fox jumps over the lazy dog"),
        0x414F_A339
    );
}

#[test]
fn the_checksum_changes_with_any_single_bit() {
    let message = *b"P4KP profile record";
    let expected = crc32(&message);
    for index in 0..message.len() {
        for bit in 0..8 {
            let mut changed = message;
            changed[index] ^= 1 << bit;
            assert_ne!(crc32(&changed), expected, "byte {index} bit {bit}");
        }
    }
}

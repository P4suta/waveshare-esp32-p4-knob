#![no_main]

use device_core::update::{PREFIX_BYTES, Revision, check};
use libfuzzer_sys::fuzz_target;

/// Chip revisions at and around the bounds that an image header can name.
const CHIPS: [u16; 4] = [0, 300, 301, u16::MAX];

// No input stops the check, and an accepted image lends printable texts and keeps its verdict on its first bytes alone.
fuzz_target!(|bytes: &[u8]| {
    for chip in CHIPS.map(Revision::new) {
        if let Ok(app) = check(bytes, chip) {
            for text in [app.version(), app.project_name(), app.framework()] {
                assert!(text.bytes().all(|byte| (0x20..=0x7E).contains(&byte)));
            }
            assert_eq!(check(&bytes[..PREFIX_BYTES], chip), Ok(app));
        }
    }
});

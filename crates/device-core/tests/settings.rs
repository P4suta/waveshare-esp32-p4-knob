use device_core::{
    record::{RecordFault, crc32},
    settings::{
        FORMAT, Haptics, KeyboardLayout, MAGIC, Percent, RECORD_BYTES, Rotation, Settings, decode,
        encode,
    },
};

const HEADER: usize = 7;
const CHECKSUM: usize = 4;
const BRIGHTNESS: usize = 7;
const DIM: usize = 8;
const SLEEP: usize = 10;
const HAPTICS: usize = 12;
const LAYOUT: usize = 13;
const ROTATION: usize = 14;

fn percent(value: u8) -> Percent {
    Percent::new(value).unwrap_or_else(|| unreachable!("test percentages are valid"))
}

fn settings(dim_after_s: u16, sleep_after_s: u16) -> Option<Settings> {
    Settings::new(
        percent(40),
        dim_after_s,
        sleep_after_s,
        Haptics::Strong,
        KeyboardLayout::Jis,
        Rotation::Half,
    )
}

fn encoded(settings: &Settings) -> Vec<u8> {
    let mut out = [0_u8; 64];
    let length = encode(settings, &mut out)
        .unwrap_or_else(|fault| unreachable!("settings fit 64 bytes: {fault:?}"));
    out[..length].to_vec()
}

fn sealed(mut record: Vec<u8>) -> Vec<u8> {
    let end = record.len() - CHECKSUM;
    let checksum = crc32(&record[MAGIC.len()..end]);
    record[end..].copy_from_slice(&checksum.to_le_bytes());
    record
}

fn rejected(changes: &[(usize, u8)]) -> Option<RecordFault> {
    let mut record = encoded(&Settings::DEFAULT);
    for (offset, value) in changes {
        record[*offset] = *value;
    }
    decode(&sealed(record)).err()
}

#[test]
fn a_percentage_lies_between_one_and_one_hundred() {
    assert_eq!(Percent::new(0), None);
    assert_eq!(Percent::new(101), None);
    assert_eq!(Percent::new(255), None);
    for value in [1, 50, 100] {
        assert_eq!(Percent::new(value).map(Percent::value), Some(value));
    }
}

#[test]
fn the_default_settings_are_valid_settings() {
    let default = Settings::DEFAULT;
    assert_eq!(
        Settings::new(
            default.brightness(),
            default.dim_after_s(),
            default.sleep_after_s(),
            default.haptics(),
            default.layout(),
            default.rotation()
        ),
        Some(default)
    );
    assert_eq!(default.brightness().value(), 60);
    assert_eq!((default.dim_after_s(), default.sleep_after_s()), (30, 120));
    assert_eq!(default.haptics(), Haptics::Medium);
    assert_eq!(default.layout(), KeyboardLayout::Us);
    assert_eq!(default.rotation(), Rotation::Upright);
}

#[test]
fn the_panel_stays_lit_for_five_seconds_and_turns_off_later_than_it_dims() {
    for (dim, sleep, valid) in [
        (0, 0, true),
        (5, 0, true),
        (4, 0, false),
        (1, 0, false),
        (0, 1, false),
        (0, 4, false),
        (0, 5, true),
        (30, 31, true),
        (30, 30, false),
        (30, 10, false),
        (u16::MAX - 1, u16::MAX, true),
        (u16::MAX, u16::MAX, false),
    ] {
        assert_eq!(
            settings(dim, sleep).is_some(),
            valid,
            "dim {dim} sleep {sleep}"
        );
    }
    let kept = settings(45, 600);
    assert_eq!(kept.map(Settings::dim_after_s), Some(45));
    assert_eq!(kept.map(Settings::sleep_after_s), Some(600));
    assert_eq!(kept.map(Settings::haptics), Some(Haptics::Strong));
    assert_eq!(kept.map(Settings::layout), Some(KeyboardLayout::Jis));
    assert_eq!(kept.map(Settings::rotation), Some(Rotation::Half));
    assert_eq!(kept.map(|kept| kept.brightness().value()), Some(40));
}

#[test]
fn settings_survive_their_record() {
    let mut all = Vec::from([Settings::DEFAULT]);
    all.extend(settings(0, 0));
    all.extend(settings(300, 3600));
    for haptics in [
        Haptics::Off,
        Haptics::Light,
        Haptics::Medium,
        Haptics::Strong,
    ] {
        for layout in [KeyboardLayout::Us, KeyboardLayout::Jis] {
            for rotation in [
                Rotation::Upright,
                Rotation::Quarter,
                Rotation::Half,
                Rotation::ThreeQuarter,
            ] {
                all.extend(Settings::new(percent(1), 5, 6, haptics, layout, rotation));
            }
        }
    }
    assert_eq!(all.len(), 35);
    for settings in all {
        let record = encoded(&settings);
        assert_eq!(record.len(), RECORD_BYTES);
        assert_eq!(decode(&record), Ok(settings));
    }
}

#[test]
fn the_record_has_the_documented_layout() {
    let record = encoded(&settings(300, 3600).unwrap_or(Settings::DEFAULT));
    let mut expected = Vec::from(*b"P4KS");
    expected.extend([FORMAT, 8, 0]);
    expected.extend([40, 0x2C, 0x01, 0x10, 0x0E, 3, 1, 2]);
    let checksum = crc32(&expected[4..]);
    expected.extend(checksum.to_le_bytes());
    assert_eq!(record, expected);
    assert_eq!(RECORD_BYTES, 19);
    assert_eq!(MAGIC, *b"P4KS");
    assert_eq!(HEADER + 8 + CHECKSUM, RECORD_BYTES);
}

#[test]
fn encoding_needs_room_for_the_whole_record() {
    let mut out = [0_u8; 64];
    assert_eq!(
        encode(&Settings::DEFAULT, &mut out[..RECORD_BYTES]),
        Ok(RECORD_BYTES)
    );
    assert_eq!(
        encode(&Settings::DEFAULT, &mut out[..RECORD_BYTES - 1]),
        Err(RecordFault::Room)
    );
}

#[test]
fn each_field_outside_its_range_is_rejected() {
    for brightness in [0, 101, 255] {
        assert_eq!(
            rejected(&[(BRIGHTNESS, brightness)]),
            Some(RecordFault::Usage),
            "{brightness}"
        );
    }
    assert_eq!(
        rejected(&[(DIM, 4), (DIM + 1, 0)]),
        Some(RecordFault::Usage)
    );
    assert_eq!(
        rejected(&[(SLEEP, 30), (SLEEP + 1, 0)]),
        Some(RecordFault::Usage)
    );
    assert_eq!(
        rejected(&[(DIM, 0), (DIM + 1, 0), (SLEEP, 4), (SLEEP + 1, 0)]),
        Some(RecordFault::Usage)
    );
    for (offset, tag) in [(HAPTICS, 4), (LAYOUT, 2), (ROTATION, 4), (HAPTICS, 255)] {
        assert_eq!(
            rejected(&[(offset, tag)]),
            Some(RecordFault::Tag(tag)),
            "offset {offset}"
        );
    }
}

#[test]
fn the_envelope_of_a_settings_record_is_checked() {
    let record = encoded(&Settings::DEFAULT);
    for length in 0..record.len() {
        assert_eq!(decode(&record[..length]), Err(RecordFault::Truncated));
    }
    let mut trailing = record.clone();
    trailing.push(0);
    assert_eq!(decode(&trailing), Err(RecordFault::Trailing));
    let mut flipped = record.clone();
    flipped[BRIGHTNESS] ^= 1;
    assert_eq!(decode(&flipped), Err(RecordFault::Checksum));
    assert_eq!(rejected(&[(4, 2)]), Some(RecordFault::Format(2)));
    let mut profile = record.clone();
    profile[3] = b'P';
    assert_eq!(decode(&profile), Err(RecordFault::Magic));
}

#[test]
fn a_longer_or_shorter_body_is_rejected() {
    let mut longer = encoded(&Settings::DEFAULT);
    let end = longer.len() - CHECKSUM;
    longer.insert(end, 0);
    longer[5] += 1;
    assert_eq!(decode(&sealed(longer)), Err(RecordFault::Leftover));

    let mut shorter = encoded(&Settings::DEFAULT);
    let end = shorter.len() - CHECKSUM;
    shorter.remove(end - 1);
    shorter[5] -= 1;
    assert_eq!(decode(&sealed(shorter)), Err(RecordFault::Truncated));
}

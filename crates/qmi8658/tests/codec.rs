use qmi8658::{
    COUNTS_PER_G, IDENTITY, IDENTITY_REGISTER, SAMPLE_BYTES, SAMPLE_START, SETUP, Sample, sample,
};

#[test]
fn the_setup_writes_the_registers_of_the_publishers_example_in_its_order() {
    assert_eq!(SETUP, [[0x02, 0x40], [0x03, 0x23], [0x08, 0x01]]);
    assert_eq!((IDENTITY_REGISTER, IDENTITY), (0x00, 0x05));
    assert_eq!((SAMPLE_START, SAMPLE_BYTES), (0x35, 6));
}

#[test]
fn one_standard_gravity_takes_the_counts_of_the_example_in_the_range_of_the_setup() {
    assert_eq!(COUNTS_PER_G, 4096);
}

#[test]
fn a_sample_takes_each_axis_low_byte_first_at_both_ends_of_the_range() {
    assert_eq!(
        sample([0x00, 0x80, 0xFF, 0x7F, 0x01, 0x00]),
        Sample {
            x: i16::MIN,
            y: i16::MAX,
            z: 1
        }
    );
    assert_eq!(
        sample([0x00, 0x10, 0x00, 0xF0, 0xFF, 0xFF]),
        Sample {
            x: 4096,
            y: -4096,
            z: -1
        }
    );
}

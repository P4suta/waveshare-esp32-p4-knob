use device_core::input::motion::MotionTuning;
use p4knob_bsp::timing::{MOTION, MOTION_PERIOD_US};

#[test]
fn a_tenth_of_standard_gravity_after_five_still_seconds_counts_as_motion() {
    assert_eq!(
        MOTION,
        MotionTuning {
            threshold: 409,
            still_us: 5_000_000,
        }
    );
    assert_eq!(MOTION_PERIOD_US, 100_000);
}

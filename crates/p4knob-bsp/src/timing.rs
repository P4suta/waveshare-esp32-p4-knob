use device_core::{
    app::{Acceleration, Tuning},
    input::{contact::GestureTiming, keys::KeyTiming, knob::KnobTiming, motion::MotionTuning},
    layout::PANEL,
};
use qmi8658::COUNTS_PER_G;

/// The time between two knob samples while a switch level settles.
pub const KNOB_SAMPLE_US: u32 = 500;
/// How many samples the knob adapter takes after the last level change before it pauses.
///
/// The samples cover the spacing and one trusted gap, so they prove the spacing to the decoder before a pause.
/// A count holds on a disturbed clock, where a measured duration could end early.
pub const KNOB_SETTLE_SAMPLES: u32 =
    (TUNING.knob.spacing_us + TUNING.knob.longest_gap_us).div_ceil(KNOB_SAMPLE_US);
/// The time between two side key samples while a key level settles.
pub const KEY_SAMPLE_US: u32 = 10_000;
/// How many samples the side key adapter takes after the last level change before it pauses.
///
/// The samples cover the hold and one trusted gap, so a disturbed clock leaves no level unsettled at a pause.
pub const KEY_SETTLE_SAMPLES: u32 =
    (TUNING.keys.hold_us + TUNING.keys.longest_gap_us).div_ceil(KEY_SAMPLE_US);
/// The time between two readings of the capacitive controller.
pub const CONTROLLER_PERIOD_US: u32 = 10_000;
/// The time between two ticks of the runtime.
pub const TICK_US: u32 = 10_000;
/// The time between two readings of the accelerometer.
pub const MOTION_PERIOD_US: u32 = 100_000;
/// The rule that turns readings of the accelerometer into motion.
///
/// A difference past a tenth of standard gravity, summed over the axes, counts as motion after five still seconds.
pub const MOTION: MotionTuning = MotionTuning {
    threshold: COUNTS_PER_G as u32 / 10,
    still_us: 5_000_000,
};

/// The limits that the decoders of the core work with on this board.
///
/// The interaction reference of the device skill states the source of each value.
pub const TUNING: Tuning = Tuning {
    knob: KnobTiming {
        hold_us: 2_000,
        spacing_us: 12_000,
        longest_gap_us: 2 * KNOB_SAMPLE_US,
    },
    gestures: GestureTiming {
        long_press_us: 500_000,
        double_tap_shortest_us: 40_000,
        double_tap_longest_us: 300_000,
        slop_px: 16,
        double_tap_reach_px: 166,
        swipe_px: 80,
    },
    panel: PANEL,
    keys: KeyTiming {
        hold_us: 30_000,
        longest_gap_us: 2 * KEY_SAMPLE_US,
    },
    longest_run: 8,
    layer_return_us: 5_000_000,
    acceleration: Acceleration {
        fast_us: 80_000,
        fastest_us: 40_000,
    },
};

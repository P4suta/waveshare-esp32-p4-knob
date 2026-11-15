use device_core::{
    app::Tuning,
    input::{contact::GestureTiming, keys::KeyTiming, knob::KnobTiming},
    layout::PANEL,
};

/// The time between two knob samples while a switch level settles.
pub const KNOB_SAMPLE_US: u32 = 500;
/// The time between two side key samples while a key level settles.
pub const KEY_SAMPLE_US: u32 = 10_000;
/// The time between two readings of the capacitive controller.
pub const CONTROLLER_PERIOD_US: u32 = 10_000;
/// The time between two ticks of the runtime.
pub const TICK_US: u32 = 10_000;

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
};

use crate::pins::Level;
use device_core::settings::Haptics;

/// How long the motor spins and then brakes for one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pulse {
    pub spin_ms: u16,
    pub brake_ms: u16,
}

/// The levels of the two inputs of the motor driver for spin, with the first input first.
pub const SPIN: [Level; 2] = [Level::High, Level::Low];
/// The levels of the two inputs of the motor driver for brake.
pub const BRAKE: [Level; 2] = [Level::High, Level::High];
/// The levels of the two inputs of the motor driver for coast.
pub const COAST: [Level; 2] = [Level::Low, Level::Low];

/// The longest time that the publisher lets the motor spin in one pulse.
pub const LONGEST_SPIN_MS: u16 = 500;

/// One pulse of the signal at the end of a countdown, a phase, or the alarm.
///
/// The settings of the ticks leave the signal alone, so an end reaches a hand that turned the ticks off.
pub const SIGNAL_PULSE: Pulse = Pulse {
    spin_ms: 200,
    brake_ms: 30,
};
/// The rest after each pulse of the signal.
pub const SIGNAL_REST_MS: u16 = 170;
/// The pulses of the signal.
pub const SIGNAL_PULSES: u8 = 3;

/// The pulse of one tick at a strength, or none when the settings turn the motor off.
///
/// The three pulses are the publisher's, and the motor needs about 30 ms to spin up.
#[must_use]
pub const fn pulse(strength: Haptics) -> Option<Pulse> {
    let (spin_ms, brake_ms) = match strength {
        Haptics::Off => return None,
        Haptics::Light => (22, 12),
        Haptics::Medium => (35, 15),
        Haptics::Strong => (50, 18),
    };
    Some(Pulse { spin_ms, brake_ms })
}

const _: () = {
    let strengths = [Haptics::Light, Haptics::Medium, Haptics::Strong];
    let mut index = 0;
    while index < strengths.len() {
        if let Some(pulse) = pulse(strengths[index]) {
            assert!(pulse.spin_ms <= LONGEST_SPIN_MS);
        }
        index += 1;
    }
    assert!(SIGNAL_PULSE.spin_ms <= LONGEST_SPIN_MS);
};

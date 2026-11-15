use device_core::settings::Haptics;

/// How long the motor spins and then brakes for one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pulse {
    pub spin_ms: u16,
    pub brake_ms: u16,
}

/// The longest time that the publisher lets the motor spin in one pulse.
pub const LONGEST_SPIN_MS: u16 = 500;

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
};

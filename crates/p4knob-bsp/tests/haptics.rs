use device_core::settings::Haptics;
use p4knob_bsp::{
    haptics::{BRAKE, COAST, LONGEST_SPIN_MS, Pulse, SPIN, pulse},
    pins::Level,
};

#[test]
fn the_drives_take_the_levels_of_the_hardware_reference() {
    assert_eq!(SPIN, [Level::High, Level::Low]);
    assert_eq!(BRAKE, [Level::High, Level::High]);
    assert_eq!(COAST, [Level::Low, Level::Low]);
}

#[test]
fn the_motor_pulses_follow_the_hardware_reference() {
    assert_eq!(pulse(Haptics::Off), None);
    assert_eq!(
        pulse(Haptics::Light),
        Some(Pulse {
            spin_ms: 22,
            brake_ms: 12
        })
    );
    assert_eq!(
        pulse(Haptics::Medium),
        Some(Pulse {
            spin_ms: 35,
            brake_ms: 15
        })
    );
    assert_eq!(
        pulse(Haptics::Strong),
        Some(Pulse {
            spin_ms: 50,
            brake_ms: 18
        })
    );
    assert_eq!(LONGEST_SPIN_MS, 500);
}

#[test]
fn every_pulse_stays_within_the_longest_spin_and_grows_with_its_strength() {
    let pulses: Vec<Pulse> = [Haptics::Light, Haptics::Medium, Haptics::Strong]
        .into_iter()
        .filter_map(pulse)
        .collect();
    assert_eq!(pulses.len(), 3);
    for pulse in &pulses {
        assert!(pulse.spin_ms > 0 && pulse.spin_ms <= LONGEST_SPIN_MS);
        assert!(pulse.brake_ms > 0 && pulse.brake_ms < pulse.spin_ms);
    }
    assert!(
        pulses
            .windows(2)
            .all(|pair| pair[0].spin_ms < pair[1].spin_ms && pair[0].brake_ms < pair[1].brake_ms)
    );
}

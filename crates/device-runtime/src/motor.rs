use crate::{
    pace::pause_ms,
    ports::{Drive, MotorIo, SettingsStore, Timebase},
    state::System,
};
use core::convert::Infallible;
use device_core::settings::{Haptics, RECORD_BYTES, Settings, decode};
use p4knob_bsp::haptics::pulse;

/// Reads the stored settings, or the defaults when the store gives no valid record.
pub fn stored(store: &mut impl SettingsStore) -> Settings {
    let mut record = [0; RECORD_BYTES];
    store
        .load(&mut record)
        .ok()
        .and_then(|()| decode(&record).ok())
        .unwrap_or(Settings::DEFAULT)
}

/// Spins and brakes the motor once for each haptic tick that the core asks for.
///
/// A tick that arrives inside a pulse waits for its end, and the ticks that wait share one pulse.
/// Every spin ends in a brake and a rest, so the motor never keeps spinning.
pub async fn motor_task(
    system: &System,
    time: &impl Timebase,
    mut motor: impl MotorIo,
    strength: Haptics,
) -> Infallible {
    motor.drive(Drive::Coast);
    loop {
        system.haptic.wait().await;
        if let Some(pulse) = pulse(strength) {
            motor.drive(Drive::Spin);
            pause_ms(time, pulse.spin_ms).await;
            motor.drive(Drive::Brake);
            pause_ms(time, pulse.brake_ms).await;
            motor.drive(Drive::Coast);
        }
    }
}

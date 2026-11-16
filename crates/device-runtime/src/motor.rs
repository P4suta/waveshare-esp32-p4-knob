use crate::{
    pace::pause_ms,
    ports::{Drive, MotorIo, Timebase},
    state::System,
};
use core::convert::Infallible;
use p4knob_bsp::haptics::pulse;

/// Spins and brakes the motor once for each haptic tick that the core asks for, with the strength of that tick.
///
/// A tick that arrives inside a pulse waits for its end, and the ticks that wait share one pulse of the last strength.
/// Every spin ends in a brake and a rest, so the motor never keeps spinning.
pub async fn motor_task(
    system: &System,
    time: &impl Timebase,
    mut motor: impl MotorIo,
) -> Infallible {
    motor.drive(Drive::Coast);
    loop {
        let strength = system.haptic.wait().await;
        if let Some(pulse) = pulse(strength) {
            motor.drive(Drive::Spin);
            pause_ms(time, pulse.spin_ms).await;
            motor.drive(Drive::Brake);
            pause_ms(time, pulse.brake_ms).await;
            motor.drive(Drive::Coast);
        }
    }
}

//! The stream of the audio chips and the sounds of the speaker.

use crate::haptics::{SIGNAL_PULSE, SIGNAL_REST_MS};
use device_core::sound::{Cue, Loudness, Tone};

/// The samples that each channel of the stream carries in one second.
pub const SAMPLE_HZ: u32 = 16_000;
/// The bits of one sample.
pub const SAMPLE_BITS: u8 = 16;
/// The cycles of the master clock in the time of one sample.
pub const MASTER_CLOCK_MULTIPLE: u16 = 256;
/// The longest time between the taking of a sample and its sound, which the stream adapter keeps.
pub const STREAM_LAG_MS: u16 = 100;
/// The samples over which a tone rises to its peak and falls from it, which take 1 ms.
pub const RAMP_SAMPLES: u32 = 16;

/// The pitch of every tone, which no device session has tuned to the speaker.
const PITCH_HZ: u16 = 2_000;
/// The rest after a tone of the signal, which ends with the rest of the motor after its pulse.
const SIGNAL_REST: Tone = Tone {
    hz: 0,
    ms: SIGNAL_PULSE.brake_ms + SIGNAL_REST_MS,
};
/// One tone of the signal, which lasts as long as the motor spins in one pulse.
const SIGNAL_TONE: Tone = Tone {
    hz: PITCH_HZ,
    ms: SIGNAL_PULSE.spin_ms,
};

/// The tones of the tick of a detent or a key.
pub const TICK: [Tone; 1] = [Tone {
    hz: PITCH_HZ,
    ms: 6,
}];
/// The tones of the signal at the end of a countdown or a phase and at a firing of `Alarm`.
///
/// Each tone starts with one pulse of the motor signal.
pub const SIGNAL: [Tone; 5] = [
    SIGNAL_TONE,
    SIGNAL_REST,
    SIGNAL_TONE,
    SIGNAL_REST,
    SIGNAL_TONE,
];
/// The loudness of the signal, which the sound setting leaves alone, so an end reaches an ear that turned the ticks off.
pub const SIGNAL_LOUDNESS: Loudness = Loudness::Loud;

/// The peak of the samples at a loudness, where the full scale is 32,767.
///
/// No device session has heard the three values, and the firmware leaves the output level of the codec at its start value.
#[must_use]
pub const fn peak(loudness: Loudness) -> i16 {
    match loudness {
        Loudness::Soft => 2_000,
        Loudness::Medium => 5_000,
        Loudness::Loud => 12_000,
    }
}

/// The tones and the peak of a sound.
#[must_use]
pub const fn sound(cue: Cue) -> (&'static [Tone], i16) {
    match cue {
        Cue::Tick(loudness) => (&TICK, peak(loudness)),
        Cue::Signal => (&SIGNAL, peak(SIGNAL_LOUDNESS)),
    }
}

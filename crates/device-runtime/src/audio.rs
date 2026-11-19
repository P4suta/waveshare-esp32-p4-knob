use crate::{
    pace::pause,
    ports::{AudioIo, Timebase},
    state::{Path, System},
};
use core::convert::Infallible;
use device_core::{
    settings::Sound,
    sound::{Cue, Voice},
    time::Micros,
};
use embassy_futures::select::{Either3, select3};
use p4knob_bsp::audio::{RAMP_SAMPLES, SAMPLE_HZ, STREAM_LAG_MS, sound};

/// The samples that the task generates before each call of the stream.
const CHUNK: usize = 160;
/// How long the task waits before it offers samples again to a stream that took none.
const RETRY_US: u64 = 2_000;
/// How long a stream may take nothing before the task drops the rest of a sound.
const STALL_US: u64 = 1_000_000;
const SECOND_US: u64 = 1_000_000;

/// Asks the bus task for the output path of the playback codec and waits for its answer.
///
/// The bus task answers each ask, and the cleared answer keeps the failure of an earlier ask away from this one.
async fn ask(system: &System, wanted: bool) -> Path {
    system.path_answers.reset();
    system.path_asks.signal(wanted);
    system.path_answers.wait().await
}

/// What the task knows about the output path and the stream.
struct Player {
    /// Whether the bus task answered last that the path runs.
    running: bool,
    /// The instant at which the stream has played every sample that it took, when it plays without a lag.
    ends: Micros,
}

impl Player {
    /// Starts the output path when it stands still, and writes the samples of a sound to the stream.
    ///
    /// A path that fails to start drops the sound, and the next sound asks again.
    /// A stream that takes nothing for a second drops the rest of the sound.
    async fn play(
        &mut self,
        system: &System,
        time: &impl Timebase,
        audio: &mut impl AudioIo,
        cue: Cue,
    ) {
        if !self.running {
            self.running = ask(system, true).await == Path::Running;
        }
        if !self.running {
            return;
        }
        let (tones, peak) = sound(cue);
        let mut voice = Voice::new(tones, SAMPLE_HZ, peak, RAMP_SAMPLES);
        let mut buffer = [0_i16; CHUNK];
        let mut progress = time.now();
        loop {
            let filled = voice.fill(&mut buffer);
            let mut left = buffer.get(..filled).unwrap_or_default();
            if left.is_empty() {
                return;
            }
            while !left.is_empty() {
                let taken = audio.play(left).min(left.len());
                let now = time.now();
                if taken == 0 {
                    if now.forward_since(progress) >= STALL_US {
                        return;
                    }
                    pause(time, RETRY_US).await;
                    continue;
                }
                left = left.get(taken..).unwrap_or_default();
                progress = now;
                let from = self.ends.0.max(now.0);
                self.ends =
                    Micros(from.saturating_add(taken as u64 * SECOND_US / u64::from(SAMPLE_HZ)));
            }
        }
    }

    /// Starts the output path for a sound setting that is on, so the first tick finds it running.
    async fn start(&mut self, system: &System) {
        if !self.running {
            self.running = ask(system, true).await == Path::Running;
        }
    }

    /// Stops a running output path once the stream has played its samples.
    async fn stop(&mut self, system: &System, time: &impl Timebase) {
        if self.running {
            let lag_us = u64::from(STREAM_LAG_MS) * 1_000;
            time.wait_until(Micros(self.ends.0.saturating_add(lag_us)))
                .await;
            self.running = ask(system, false).await == Path::Running;
        }
    }
}

/// Plays each sound that the core asks for, and keeps the output path of the playback codec running while a sound needs it.
///
/// The path runs while the sound setting is on, so a tick starts without a wait for the codec.
/// With the setting off, the signal of an end starts the path, and the path stops after the last sample of the signal.
/// The signal comes ahead of a tick that waits, and a tick that arrives during the signal makes no sound.
/// A sound that arrives while another one plays waits for its end.
/// A setting that turns on and each sound ask for a path that stands still once, so a codec that refuses costs one walk each.
pub async fn audio_task(
    system: &System,
    time: &impl Timebase,
    mut audio: impl AudioIo,
    sound: Sound,
) -> Infallible {
    let mut on = sound != Sound::Off;
    let mut player = Player {
        running: false,
        ends: time.now(),
    };
    if on {
        player.start(system).await;
    }
    loop {
        let event = select3(
            system.sound_signal.wait(),
            system.sound_tick.wait(),
            system.sounds.wait(),
        )
        .await;
        // A setting that changed in the transition of a sound applies ahead of the sound.
        let changed = match event {
            Either3::Third(sound) => Some(sound),
            Either3::First(()) | Either3::Second(_) => system.sounds.try_take(),
        };
        if let Some(sound) = changed {
            on = sound != Sound::Off;
        }
        match event {
            Either3::First(()) => {
                player.play(system, time, &mut audio, Cue::Signal).await;
                system.sound_tick.reset();
            }
            Either3::Second(loudness) => {
                player
                    .play(system, time, &mut audio, Cue::Tick(loudness))
                    .await;
            }
            Either3::Third(_) => {
                if on {
                    player.start(system).await;
                }
            }
        }
        if !on {
            player.stop(system, time).await;
        }
    }
}

use crate::{
    pace::pause,
    ports::{AudioIo, Timebase},
    state::System,
};
use core::convert::Infallible;
use device_core::{
    diagnostics::{AudioCounters, CodecPath, MicrophoneReading, loudest},
    settings::Sound,
    sound::{Cue, Voice},
    time::Micros,
};
use embassy_futures::select::{Either, Either4, select, select4};
use p4knob_bsp::audio::{
    LISTEN_PERIOD_MS, RAMP_SAMPLES, SAMPLE_HZ, STREAM_BUFFER_FRAMES, STREAM_BUFFERS, STREAM_LAG_MS,
    sound,
};

/// The samples that the task generates before each call of the stream.
const CHUNK: usize = 160;
/// How long the task waits before it offers samples again to a stream that took none.
const RETRY_US: u64 = 2_000;
/// How long a stream may take nothing before the task drops the rest of a sound.
const STALL_US: u64 = 1_000_000;
const SECOND_US: u64 = 1_000_000;

/// Changes the counters that the audio page shows.
fn tally(system: &System, change: impl FnOnce(&mut AudioCounters)) {
    let mut counters = system.audio.get();
    change(&mut counters);
    system.audio.set(counters);
}

/// Asks the bus task for the output path of the playback codec, waits for its answer, and keeps the answer for the audio page.
///
/// The bus task answers each ask, and the cleared answer keeps the failure of an earlier ask away from this one.
async fn ask(system: &System, wanted: bool) -> CodecPath {
    system.path_answers.reset();
    system.path_asks.signal(wanted);
    let path = system.path_answers.wait().await;
    tally(system, |counters| counters.path = Some(path));
    path
}

/// What became of one sound.
enum Outcome {
    /// The stream took every sample.
    Played,
    /// The output path failed to start.
    Refused,
    /// The stream took nothing for a second and left samples of the sound behind.
    Dropped,
}

/// What the task knows about the output path and the stream.
struct Player {
    /// Whether the bus task answered last that the path runs.
    running: bool,
    /// The instant at which the stream has played every sample that it took, when it plays without a lag.
    ends: Micros,
}

impl Player {
    /// Plays a sound and counts what became of it for the audio page.
    async fn sound(
        &mut self,
        system: &System,
        time: &impl Timebase,
        audio: &mut impl AudioIo,
        cue: Cue,
    ) {
        let outcome = self.play(system, time, audio, cue).await;
        tally(system, |counters| {
            let count = match outcome {
                Outcome::Played => &mut counters.sounds,
                Outcome::Refused => &mut counters.refused,
                Outcome::Dropped => &mut counters.dropped,
            };
            *count = count.saturating_add(1);
        });
    }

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
    ) -> Outcome {
        if !self.running {
            self.running = ask(system, true).await == CodecPath::Running;
        }
        if !self.running {
            return Outcome::Refused;
        }
        let (tones, peak) = sound(cue);
        let mut voice = Voice::new(tones, SAMPLE_HZ, peak, RAMP_SAMPLES);
        let mut buffer = [0_i16; CHUNK];
        let mut progress = time.now();
        loop {
            let filled = voice.fill(&mut buffer);
            let mut left = buffer.get(..filled).unwrap_or_default();
            if left.is_empty() {
                return Outcome::Played;
            }
            while !left.is_empty() {
                let taken = audio.play(left).min(left.len());
                let now = time.now();
                if taken == 0 {
                    if now.forward_since(progress) >= STALL_US {
                        return Outcome::Dropped;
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
            self.running = ask(system, true).await == CodecPath::Running;
        }
    }

    /// Stops a running output path once the stream has played its samples.
    async fn stop(&mut self, system: &System, time: &impl Timebase) {
        if self.running {
            let lag_us = u64::from(STREAM_LAG_MS) * 1_000;
            time.wait_until(Micros(self.ends.0.saturating_add(lag_us)))
                .await;
            self.running = ask(system, false).await == CodecPath::Running;
        }
    }
}

/// The frames that one call of the input channel gives at most, one buffer of the ring.
const DRAIN_FRAMES: usize = STREAM_BUFFER_FRAMES as usize;

/// Asks the bus task for the input path of the input codec, waits for its answer, and keeps the answer for the microphones page.
async fn ask_input(system: &System, wanted: bool) {
    system.input_answers.reset();
    system.input_asks.signal(wanted);
    let path = system.input_answers.wait().await;
    system.microphones.set(MicrophoneReading {
        path: Some(path),
        ..system.microphones.get()
    });
}

/// Takes every frame that waits in the input channel and merges the loudest sample of each microphone into the reading.
///
/// The frames live in this function alone, so they take no room in the future of the task.
fn drain(system: &System, audio: &mut impl AudioIo) {
    let mut frames = [[0_i16; 2]; DRAIN_FRAMES];
    // The ring holds no more buffers than this, so the drain ends even under a stream that keeps giving frames.
    for _ in 0..=STREAM_BUFFERS {
        let given = audio.listen(&mut frames).min(frames.len());
        let Some(peaks) = frames.get(..given).and_then(loudest) else {
            return;
        };
        system
            .microphones
            .set(system.microphones.get().with_peaks(peaks));
        if given < frames.len() {
            return;
        }
    }
}

/// Takes every frame that waits in the input channel and drops it, so frames from before the input path ran reach no reading.
fn discard(audio: &mut impl AudioIo) {
    let mut frames = [[0_i16; 2]; DRAIN_FRAMES];
    for _ in 0..=STREAM_BUFFERS {
        if audio.listen(&mut frames) < frames.len() {
            return;
        }
    }
}

/// Whether the microphones page needs the input path, and when the next drain of the input channel comes.
struct Listener {
    wanted: bool,
    next: Micros,
}

impl Listener {
    /// Waits for a change of the microphones page, or for the next drain while the page needs the input path.
    ///
    /// Gives the change, or none for a drain, so no drain wakes the task while the page stays closed.
    async fn event(&self, system: &System, time: &impl Timebase) -> Option<bool> {
        if !self.wanted {
            return Some(system.listening.wait().await);
        }
        match select(system.listening.wait(), time.wait_until(self.next)).await {
            Either::First(wanted) => Some(wanted),
            Either::Second(()) => None,
        }
    }

    /// Follows a change of the microphones page, or drains the input channel.
    async fn follow(
        &mut self,
        system: &System,
        time: &impl Timebase,
        audio: &mut impl AudioIo,
        event: Option<bool>,
    ) {
        let period_us = u64::from(LISTEN_PERIOD_MS) * 1_000;
        match event {
            Some(wanted) if wanted != self.wanted => {
                self.wanted = wanted;
                ask_input(system, wanted).await;
                if wanted {
                    discard(audio);
                }
                self.next = Micros(time.now().0.saturating_add(period_us));
            }
            Some(_) => {}
            None => {
                drain(system, audio);
                self.next = Micros(self.next.0.max(time.now().0).saturating_add(period_us));
            }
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
///
/// The task also keeps the input path running while the microphones page shows on a lit panel, and it drains the input channel on a period then.
/// A sound holds the task, so the input channel drops the frames that wait longer than its queue holds during a long sound.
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
    let mut listener = Listener {
        wanted: false,
        next: time.now(),
    };
    if on {
        player.start(system).await;
    }
    loop {
        let event = select4(
            system.sound_signal.wait(),
            system.sound_tick.wait(),
            system.sounds.wait(),
            listener.event(system, time),
        )
        .await;
        // A setting that changed in the transition of a sound applies ahead of the sound.
        let changed = match event {
            Either4::Third(sound) => Some(sound),
            Either4::First(()) | Either4::Second(_) => system.sounds.try_take(),
            Either4::Fourth(_) => None,
        };
        if let Some(sound) = changed {
            on = sound != Sound::Off;
        }
        match event {
            Either4::First(()) => {
                player.sound(system, time, &mut audio, Cue::Signal).await;
                system.sound_tick.reset();
            }
            Either4::Second(loudness) => {
                player
                    .sound(system, time, &mut audio, Cue::Tick(loudness))
                    .await;
            }
            Either4::Third(_) => {
                if on {
                    player.start(system).await;
                }
            }
            Either4::Fourth(listened) => {
                listener.follow(system, time, &mut audio, listened).await;
            }
        }
        if !on {
            player.stop(system, time).await;
        }
    }
}

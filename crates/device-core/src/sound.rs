//! The sounds of the speaker and the samples of their tones.

/// The loudness of a sound of the speaker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loudness {
    Soft,
    Medium,
    Loud,
}

/// A sound that the speaker owes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// One tick for a detent or a key.
    Tick(Loudness),
    /// The tones at the end of a countdown or a phase and at a firing of `Alarm`.
    Signal,
}

/// One part of a sound, which is a tone, or a rest for a pitch of zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tone {
    pub hz: u16,
    pub ms: u16,
}

/// One turn of the wave in the units of the phase.
const TURN: u64 = 1 << 32;
/// The height of a crest before the peak scales it, which is also half a turn in the upper bits of the phase.
const CREST: i64 = 1 << 15;

/// How many samples a tone takes.
const fn samples_of(tone: Tone, sample_hz: u32) -> u32 {
    let samples = tone.ms as u64 * sample_hz as u64 / 1_000;
    if samples > u32::MAX as u64 {
        u32::MAX
    } else {
        samples as u32
    }
}

/// How far the phase moves from one sample to the next, where a pitch past the sample rate wraps around.
const fn step(hz: u16, sample_hz: u32) -> u32 {
    if sample_hz == 0 {
        return 0;
    }
    (hz as u64 * TURN / sample_hz as u64) as u32
}

/// The generator of the samples of a row of tones.
///
/// A parabola stands for each half of the wave, which stays within 6 percent of a sine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Voice<'a> {
    tones: &'a [Tone],
    sample_hz: u32,
    peak: i16,
    ramp: u32,
    /// The tone of the next sample.
    tone: usize,
    /// The place of the next sample in its tone.
    place: u32,
    /// The phase of the next sample, where the whole range is one turn.
    phase: u32,
}

impl<'a> Voice<'a> {
    /// Starts at the first tone, for a stream of `sample_hz` samples in a second.
    ///
    /// Each tone rises to the peak over `ramp` samples and falls over as many, so its first and last samples are zero.
    /// A ramp of zero changes no sample of the wave.
    #[must_use]
    pub const fn new(tones: &'a [Tone], sample_hz: u32, peak: i16, ramp: u32) -> Self {
        Self {
            tones,
            sample_hz,
            peak,
            ramp,
            tone: 0,
            place: 0,
            phase: 0,
        }
    }

    /// How many samples a row of tones takes.
    #[must_use]
    pub const fn length(tones: &[Tone], sample_hz: u32) -> u32 {
        let mut total = 0_u32;
        let mut index = 0;
        while index < tones.len() {
            total = total.saturating_add(samples_of(tones[index], sample_hz));
            index += 1;
        }
        total
    }

    /// Writes the next samples and returns how many it wrote, which is zero after the last tone.
    pub fn fill(&mut self, samples: &mut [i16]) -> usize {
        let mut written = 0;
        for slot in samples.iter_mut() {
            let Some(sample) = self.next() else {
                break;
            };
            *slot = sample;
            written += 1;
        }
        written
    }

    /// The next sample, or none after the last tone.
    fn next(&mut self) -> Option<i16> {
        loop {
            let tone = *self.tones.get(self.tone)?;
            let total = samples_of(tone, self.sample_hz);
            if self.place < total {
                let sample = self.sample(total);
                self.place += 1;
                self.phase = self.phase.wrapping_add(step(tone.hz, self.sample_hz));
                return Some(sample);
            }
            self.tone += 1;
            self.place = 0;
            self.phase = 0;
        }
    }

    /// The sample at the present place and phase of a tone of `total` samples.
    fn sample(&self, total: u32) -> i16 {
        let turn = self.phase >> 16;
        let half = i64::from(turn) % CREST;
        let height = 4 * half * (CREST - half) / CREST;
        let (rise, ramp) = if self.ramp == 0 {
            (1, 1)
        } else {
            let edge = self.place.min(total - 1 - self.place);
            (i64::from(edge.min(self.ramp)), i64::from(self.ramp))
        };
        let size = i64::from(self.peak).abs() * height * rise / (CREST * ramp);
        let rising = i64::from(turn) < CREST;
        let value = if rising == (self.peak >= 0) {
            size
        } else {
            -size
        };
        value.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16
    }
}

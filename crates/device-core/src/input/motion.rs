//! The decision that a reading of the accelerometer moved the device after a still period.

use crate::time::Micros;

/// One reading of the accelerometer in counts along each axis, with its instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionSample {
    pub at: Micros,
    pub x: i16,
    pub y: i16,
    pub z: i16,
}

/// The rule that turns readings into motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionTuning {
    /// The largest difference from the reference, summed over the axes in counts, that still counts as still.
    pub threshold: u32,
    /// How long the readings stay within the threshold before a difference past it counts as motion.
    pub still_us: u64,
}

/// The reading that the next reading compares with, which began the present still period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Motion {
    tuning: MotionTuning,
    reference: Option<MotionSample>,
}

impl Motion {
    #[must_use]
    pub const fn new(tuning: MotionTuning) -> Self {
        Self {
            tuning,
            reference: None,
        }
    }

    /// Takes a reading, and reports whether it moved the device after a still period.
    ///
    /// The first reading sets the reference alone.
    /// A reading past the threshold becomes the reference and starts a new still period, so a device that keeps moving never counts.
    #[must_use]
    pub fn sample(self, sample: MotionSample) -> (Self, bool) {
        let Some(reference) = self.reference else {
            return (self.from(sample), false);
        };
        if distance(reference, sample) <= self.tuning.threshold {
            return (self, false);
        }
        let still = sample.at.forward_since(reference.at) >= self.tuning.still_us;
        (self.from(sample), still)
    }

    const fn from(self, reference: MotionSample) -> Self {
        Self {
            reference: Some(reference),
            ..self
        }
    }
}

/// The difference of two readings, summed over the axes.
fn distance(from: MotionSample, to: MotionSample) -> u32 {
    [(from.x, to.x), (from.y, to.y), (from.z, to.z)]
        .into_iter()
        .map(|(before, after)| (i32::from(after) - i32::from(before)).unsigned_abs())
        .sum()
}

/// A reading of the adapter's clock in microseconds.
///
/// The clock can move backward while the vibration motor runs, so no rule may assume that readings increase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Micros(pub u64);

impl Micros {
    /// The microseconds from `earlier` to this reading, or zero when the clock moved backward.
    #[must_use]
    pub const fn forward_since(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0)
    }
}

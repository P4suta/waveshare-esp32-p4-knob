//! The control orders that an adapter hands its thread through a bounded queue.

/// What became of one offer of an order to a bounded queue.
#[derive(Debug, PartialEq, Eq)]
pub enum Offer<T> {
    /// The queue took the order.
    Taken,
    /// The queue was full and handed the order back.
    Full(T),
    /// The thread ended, so the order dropped.
    Gone,
}

/// Where a control order went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placed {
    /// The queue took the order.
    Queued,
    /// The queue was full, so the adapter holds the order for its next offer.
    Held,
    /// The thread ended, so the order dropped.
    Dropped,
}

/// The last control order that a full queue refused, which the adapter offers again at each read of its changes.
///
/// A later control order replaces the held one, because each control order supersedes the ones before it.
#[derive(Debug, PartialEq, Eq)]
pub struct Held<T>(Option<T>);

impl<T> Held<T> {
    /// Starts without a held order.
    #[must_use]
    pub const fn new() -> Self {
        Self(None)
    }

    /// Offers a control order in place of the held one, and holds it while the queue is full.
    pub fn order(&mut self, order: T, offer: impl FnOnce(T) -> Offer<T>) -> Placed {
        self.0 = None;
        self.place(order, offer)
    }

    /// Offers the held order again, and returns where it went, or none without a held order.
    pub fn retry(&mut self, offer: impl FnOnce(T) -> Offer<T>) -> Option<Placed> {
        let order = self.0.take()?;
        Some(self.place(order, offer))
    }

    /// Drops the held order, because an order of another kind superseded it.
    pub fn clear(&mut self) {
        self.0 = None;
    }

    /// Whether the adapter holds an order.
    #[must_use]
    pub const fn holds(&self) -> bool {
        self.0.is_some()
    }

    fn place(&mut self, order: T, offer: impl FnOnce(T) -> Offer<T>) -> Placed {
        match offer(order) {
            Offer::Taken => Placed::Queued,
            Offer::Full(order) => {
                self.0 = Some(order);
                Placed::Held
            }
            Offer::Gone => Placed::Dropped,
        }
    }
}

impl<T> Default for Held<T> {
    fn default() -> Self {
        Self::new()
    }
}

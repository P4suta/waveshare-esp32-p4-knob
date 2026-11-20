//! The offer of an order to the bounded queue of a thread.

use p4knob_bsp::order::Offer;
use std::sync::mpsc::{SyncSender, TrySendError};

/// Offers an order to the queue of a thread, which hands the order back while the queue is full.
///
/// A port without a thread counts as a thread that ended.
pub fn offer<T>(orders: Option<&SyncSender<T>>, order: T) -> Offer<T> {
    match orders.map(|orders| orders.try_send(order)) {
        Some(Ok(())) => Offer::Taken,
        Some(Err(TrySendError::Full(order))) => Offer::Full(order),
        Some(Err(TrySendError::Disconnected(_))) | None => Offer::Gone,
    }
}

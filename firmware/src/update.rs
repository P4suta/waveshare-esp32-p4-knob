//! The update slots of the partition table behind the update API of the framework.

use crate::ffi::chip::ChipReport;
use device_core::update::Revision;
use device_runtime::ports::{UpdateFault, UpdateIo};
use esp_idf_svc::{
    hal::reset::restart,
    ota::{EspOta, SlotState},
    sys::{ESP_ERR_INVALID_STATE, ESP_ERR_TIMEOUT, EspError, OTA_WITH_SEQUENTIAL_WRITES},
};
use std::{
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    thread,
    time::Duration,
};

/// The stack of the update thread, which writes the flash and checks a finished image.
const STACK_BYTES: usize = 8192;
/// The time that the confirmation of a finished update gets to leave the serial interface before the chip restarts.
const CONFIRMATION_WAIT: Duration = Duration::from_millis(300);
/// The longest wait for the update thread to confirm the running image, which a flash write of the slot data can take.
const CONFIRM_LIMIT: Duration = Duration::from_secs(2);
/// The image size that makes the framework erase each sector of the slot when the writes reach it.
const SEQUENTIAL: usize = OTA_WITH_SEQUENTIAL_WRITES as usize;

/// One call of the port, which the update thread carries out.
enum Order {
    Begin,
    Write(Vec<u8>),
    Finish,
    Abandon,
    /// Confirms the running image, and answers on a channel of its own, because another thread than the device tasks asks.
    Confirm(SyncSender<Confirmed>),
}

/// The outcome of one order.
type Outcome = Result<(), EspError>;

/// The slot state of the running image before its confirmation, and whether the confirmation marked the image as good.
#[derive(Debug, Clone, Copy)]
pub struct Confirmation {
    /// The state as a word of the console: `valid`, `unverified`, `invalid`, `factory`, or `unknown`.
    pub state: &'static str,
    /// Whether the image waited for its confirmation and the update API marked it as good.
    pub confirmed: bool,
}

/// The outcome of a confirmation.
pub type Confirmed = Result<Confirmation, EspError>;

/// A handle that confirms the running image, so no later reset returns to the image before it.
///
/// The update API takes one instance at a time, which the update thread keeps, so the handle hands the thread an order.
#[derive(Clone)]
pub struct Confirmer(SyncSender<Order>);

impl Confirmer {
    /// Confirms the running image and waits for the answer of the update thread.
    ///
    /// # Errors
    ///
    /// Returns the fault of the update API, or a time-out when the update thread doesn't answer.
    pub fn confirm(&self) -> Confirmed {
        let timeout = EspError::from_infallible::<ESP_ERR_TIMEOUT>();
        let (reply, answer) = sync_channel(1);
        self.0.send(Order::Confirm(reply)).map_err(|_| timeout)?;
        answer.recv_timeout(CONFIRM_LIMIT).map_err(|_| timeout)?
    }
}

/// The update slots of the partition table behind the update API of the framework.
///
/// An update of the framework borrows the one instance of the API, so a thread keeps both in its frame across the calls of the port.
/// Each call hands the thread one order and waits for its outcome, so the device tasks wait for a flash write as they would on their own thread.
/// The framework erases each sector of the slot when the writes reach it, so no call erases the whole slot at once.
/// A port whose thread failed to start refuses each update.
pub struct OtaSlots {
    worker: Option<(SyncSender<Order>, Receiver<Outcome>)>,
    revision: Revision,
}

impl OtaSlots {
    /// Starts the thread of the update API and reads the revision of the chip.
    ///
    /// The framework gives the revision as the major revision times 100 plus the minor revision, which is the count of the update check.
    #[must_use]
    pub fn start() -> Self {
        let revision = Revision::new(ChipReport::read().revision);
        let (orders, taken) = sync_channel(1);
        let (answers, outcomes) = sync_channel(1);
        let spawned = thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn(move || serve(&taken, &answers));
        let worker = match spawned {
            Ok(_) => Some((orders, outcomes)),
            Err(error) => {
                log::warn!("update thread failed to start, so the device takes no update: {error}");
                None
            }
        };
        Self { worker, revision }
    }

    /// A handle that confirms the running image from another thread, or none when the update thread failed to start.
    #[must_use]
    pub fn confirmer(&self) -> Option<Confirmer> {
        self.worker
            .as_ref()
            .map(|(orders, _)| Confirmer(orders.clone()))
    }

    /// Hands the thread one order and waits for its outcome.
    fn order(&self, order: Order) -> Result<(), UpdateFault> {
        let (orders, outcomes) = self.worker.as_ref().ok_or(UpdateFault)?;
        orders.send(order).map_err(|_| UpdateFault)?;
        match outcomes.recv() {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => {
                log::warn!("update slot refused a step: {error}");
                Err(UpdateFault)
            }
            Err(_) => Err(UpdateFault),
        }
    }
}

impl UpdateIo for OtaSlots {
    fn revision(&self) -> Revision {
        self.revision
    }

    fn begin(&mut self, length: u32) -> Result<(), UpdateFault> {
        log::info!("update opens an image of {length} bytes");
        self.order(Order::Begin)
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), UpdateFault> {
        self.order(Order::Write(bytes.to_vec()))
    }

    fn finish(&mut self) -> Result<(), UpdateFault> {
        self.order(Order::Finish)
    }

    fn abandon(&mut self) {
        // The thread drops the update, and the framework aborts it, so the port has no use for the outcome.
        let _abandoned = self.order(Order::Abandon);
    }

    /// Restarts the chip after a pause, so the confirmation leaves first and the bootloader starts the new image.
    fn boot(&mut self) {
        log::info!("update finished, so the chip restarts into the new image");
        thread::sleep(CONFIRMATION_WAIT);
        restart();
    }
}

/// Carries out the orders of the port until the port drops.
fn serve(orders: &Receiver<Order>, outcomes: &SyncSender<Outcome>) {
    let mut ota = match EspOta::new() {
        Ok(ota) => ota,
        Err(error) => {
            log::warn!("update API failed to start, so each update fails: {error}");
            for order in orders {
                match order {
                    Order::Confirm(reply) => reply_to(&reply, Err(error)),
                    Order::Begin | Order::Write(_) | Order::Finish | Order::Abandon => {
                        answer(outcomes, Err(error));
                    }
                }
            }
            return;
        }
    };
    let mut next = orders.recv().ok();
    while let Some(order) = next {
        next = match order {
            Order::Begin => session(&mut ota, orders, outcomes),
            Order::Write(_) | Order::Finish => {
                answer(
                    outcomes,
                    Err(EspError::from_infallible::<ESP_ERR_INVALID_STATE>()),
                );
                orders.recv().ok()
            }
            Order::Abandon => {
                answer(outcomes, Ok(()));
                orders.recv().ok()
            }
            Order::Confirm(reply) => {
                reply_to(&reply, confirm(&mut ota));
                orders.recv().ok()
            }
        };
    }
}

/// Marks the running image as good when it waits for its confirmation.
fn confirm(ota: &mut EspOta) -> Confirmed {
    let state = ota.get_running_slot()?.state;
    let word = match state {
        SlotState::Valid => "valid",
        SlotState::Unverified => "unverified",
        SlotState::Invalid => "invalid",
        SlotState::Factory => "factory",
        SlotState::Unknown => "unknown",
    };
    let confirmed = state == SlotState::Unverified;
    if confirmed {
        ota.mark_running_slot_valid()?;
    }
    Ok(Confirmation {
        state: word,
        confirmed,
    })
}

/// Writes one update until it ends, and returns the order after it.
///
/// The framework aborts an update that drops, so a new beginning and a port that left abandon the update too.
/// The framework refuses an update while the running image waits for its confirmation, so a running image that takes an update counts as good first.
fn session(
    ota: &mut EspOta,
    orders: &Receiver<Order>,
    outcomes: &SyncSender<Outcome>,
) -> Option<Order> {
    let confirmed = confirm(ota);
    if let Err(error) = confirmed {
        log::warn!("running image stays unconfirmed before an update: {error}");
    }
    let mut update = match ota.initiate_update_with_known_size(SEQUENTIAL) {
        Ok(update) => update,
        Err(error) => {
            answer(outcomes, Err(error));
            return orders.recv().ok();
        }
    };
    answer(outcomes, Ok(()));
    loop {
        match orders.recv().ok()? {
            Order::Write(bytes) => answer(outcomes, update.write(&bytes)),
            Order::Finish => {
                // The framework checks the whole image before it names the slot for the next start.
                answer(outcomes, update.complete());
                return orders.recv().ok();
            }
            Order::Abandon => {
                drop(update);
                answer(outcomes, Ok(()));
                return orders.recv().ok();
            }
            Order::Begin => return Some(Order::Begin),
            // The update borrows the API, so a confirmation during an update repeats the one at its beginning.
            Order::Confirm(reply) => reply_to(&reply, confirmed),
        }
    }
}

/// Hands the outcome of an order to the port, which waits for it.
///
/// The host link names a failed order with one refusal, so the console names the error of the framework behind it.
fn answer(outcomes: &SyncSender<Outcome>, outcome: Outcome) {
    if let Err(error) = &outcome {
        log::warn!("update order failed: {error}");
    }
    if outcomes.send(outcome).is_err() {
        log::warn!("update port left before the outcome of its order");
    }
}

/// Hands the outcome of a confirmation to the thread that asked for it.
fn reply_to(reply: &SyncSender<Confirmed>, outcome: Confirmed) {
    if reply.send(outcome).is_err() {
        log::warn!("the thread that asked for a confirmation left before its outcome");
    }
}

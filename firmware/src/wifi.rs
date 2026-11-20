//! The Wi-Fi radio of the coprocessor behind the patched `EspWifi` of the vendored `esp-idf-svc`.

use crate::{
    board::Resting,
    ffi::{extconn::RadioLink, station::Station},
    order::offer,
};
use core::future::pending;
use device_runtime::ports::{WifiChange, WifiIo};
use embassy_time::Timer;
use esp_idf_svc::{
    eventloop::EspSystemEventLoop,
    hal::{cpu::Core, modem::WifiModem, task::thread::ThreadSpawnConfiguration},
    sys::{ESP_ERR_INVALID_STATE, EspError},
    wifi::{BlockingWifi, ClientConfiguration, Configuration, EspWifi},
};
use p4knob_bsp::order::{Held as HeldOrder, Offer, Placed};
use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, sync_channel},
    thread,
    time::Duration,
};

/// The stack of the radio thread, which starts the coprocessor and waits for the driver of the framework.
const STACK_BYTES: usize = 16_384;
/// The orders and the changes that wait between the port and the radio thread at most.
const QUEUE: usize = 4;
/// The time between two reads of the changes of the radio thread, which bounds the delay of a change of the link.
const POLL_MILLISECONDS: u64 = 50;
/// The time between two checks of a joined link on the radio thread.
const WATCH: Duration = Duration::from_millis(500);
/// The longest wait for the driver to report that the radio left its network.
const LEAVE_LIMIT: Duration = Duration::from_secs(5);

/// What the board hands the radio thread.
pub struct RadioParts {
    pub modem: WifiModem<'static>,
    pub events: EspSystemEventLoop,
    /// The enable line of the coprocessor, which the component drives by its number once the coprocessor starts.
    pub enable: Resting,
}

/// One call of the port with the number of its join or its leave.
///
/// The station settings hold the passphrase, so the order has no debug form.
enum Order {
    Join { number: u32, station: Station },
    Leave { number: u32 },
}

/// The Wi-Fi radio, which a thread of its own starts and drives.
///
/// The thread starts the coprocessor at the first join and starts it again at each later join after a failed start.
/// A failed start fails its join, so the waits of the station of the core pace the starts too.
/// Each change carries the number of its join, and the port drops a change of an earlier join or of a join before a leave.
/// A leave that the full queue refused waits in the port and goes to the thread at a later read of the changes.
/// A later join that enters the queue replaces that leave.
/// A port whose thread failed to start fails each join.
pub struct RadioWifi {
    orders: Option<SyncSender<Order>>,
    changes: Option<Receiver<(u32, WifiChange)>>,
    /// The number of the last join or leave.
    number: u32,
    /// A change that the port decided without the thread, such as a join that the thread can't take.
    owed: Option<WifiChange>,
    /// The number of the last leave that the full queue refused, which keeps no join and no passphrase.
    held: HeldOrder<u32>,
}

impl RadioWifi {
    /// Starts the radio thread on the second core, away from the device tasks, or a port without a thread for missing parts.
    ///
    /// The coprocessor stays off until the first join, so a board without credentials keeps regulator channel 4 and the card host free.
    #[must_use]
    pub fn start(parts: Option<RadioParts>) -> Self {
        let Some(parts) = parts else {
            return Self {
                orders: None,
                changes: None,
                number: 0,
                owed: None,
                held: HeldOrder::new(),
            };
        };
        let (orders, taken) = sync_channel(QUEUE);
        let (reports, changes) = sync_channel(QUEUE);
        let pinned = ThreadSpawnConfiguration {
            pin_to_core: Some(Core::Core1),
            stack_size: STACK_BYTES,
            ..ThreadSpawnConfiguration::default()
        }
        .set();
        let spawned = thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn(move || serve(parts, &taken, &reports));
        if let Err(error) = pinned.and_then(|()| ThreadSpawnConfiguration::default().set()) {
            log::warn!("radio thread takes the default spawn settings: {error}");
        }
        let started = match spawned {
            Ok(_) => Some((orders, changes)),
            Err(error) => {
                log::warn!("radio thread failed to start, so the device joins no network: {error}");
                None
            }
        };
        let (orders, changes) = started.unzip();
        Self {
            orders,
            changes,
            number: 0,
            owed: None,
            held: HeldOrder::new(),
        }
    }

    /// Queues a join for the thread, and fails a join that the thread can't take.
    fn order_join(&mut self, number: u32, station: Station) {
        // The refusal drops the order with its station settings at once, so no passphrase waits in it.
        let refused = match offer(self.orders.as_ref(), Order::Join { number, station }) {
            Offer::Taken => {
                // The thread leaves the network before each join, so a queued join replaces a held leave.
                self.held.clear();
                return;
            }
            Offer::Full(_) => "the radio thread is busy",
            Offer::Gone => "the radio thread is gone",
        };
        log::warn!("wifi order dropped: {refused}");
        self.owed = Some(WifiChange::Failed);
    }

    /// Offers the held leave to the thread again.
    fn retry(&mut self) {
        let orders = self.orders.as_ref();
        match self.held.retry(|number| offer_leave(orders, number)) {
            Some(Placed::Queued) => log::info!("wifi leave reached the radio thread after a wait"),
            Some(Placed::Dropped) => log::warn!("wifi order dropped: the radio thread is gone"),
            Some(Placed::Held) | None => {}
        }
    }
}

/// Offers a leave to the queue of the thread, which hands back its number while the queue is full.
fn offer_leave(orders: Option<&SyncSender<Order>>, number: u32) -> Offer<u32> {
    match offer(orders, Order::Leave { number }) {
        Offer::Taken => Offer::Taken,
        Offer::Full(_) => Offer::Full(number),
        Offer::Gone => Offer::Gone,
    }
}

impl WifiIo for RadioWifi {
    fn present(&self) -> bool {
        // The orders exist once the thread started with the radio parts, and a missing part or a failed spawn leaves none.
        self.orders.is_some()
    }

    fn join(&mut self, ssid: &[u8], passphrase: Option<&[u8]>) {
        self.number = self.number.wrapping_add(1);
        self.owed = None;
        let passphrase_length = passphrase.map_or(0, <[u8]>::len);
        log::info!(
            "wifi joins a network name of {} octets with a passphrase of {passphrase_length} characters",
            ssid.len()
        );
        match Station::new(ssid, passphrase) {
            Some(station) => self.order_join(self.number, station),
            None => {
                log::warn!(
                    "wifi can't carry a network name of {} octets with a passphrase of {passphrase_length} characters",
                    ssid.len()
                );
                self.owed = Some(WifiChange::Failed);
            }
        }
    }

    fn leave(&mut self) {
        self.number = self.number.wrapping_add(1);
        self.owed = None;
        let orders = self.orders.as_ref();
        match self
            .held
            .order(self.number, |number| offer_leave(orders, number))
        {
            Placed::Queued => {}
            Placed::Held => log::warn!("wifi leave waits, because the radio thread is busy"),
            Placed::Dropped => log::warn!("wifi order dropped: the radio thread is gone"),
        }
    }

    async fn changed(&mut self) -> WifiChange {
        loop {
            self.retry();
            if let Some(change) = self.owed.take() {
                return change;
            }
            let Some(changes) = self.changes.as_ref() else {
                return pending().await;
            };
            match changes.try_recv() {
                Ok((number, change)) if number == self.number => return change,
                // A change of an earlier join or of a join before a leave never counts.
                Ok(_) => {}
                Err(TryRecvError::Empty) => Timer::after_millis(POLL_MILLISECONDS).await,
                Err(TryRecvError::Disconnected) => return pending().await,
            }
        }
    }
}

/// Leaves the joined network and waits up to [`LEAVE_LIMIT`] for the driver to report it.
///
/// The blocking driver of the vendored crate waits for that report without a limit, so a lost event would hold the radio thread.
fn disconnect(driver: &mut BlockingWifi<EspWifi<'static>>) -> Result<(), EspError> {
    driver.wifi_mut().disconnect()?;
    driver.wifi_wait_while(|| driver.wifi().is_connected(), Some(LEAVE_LIMIT))
}

/// The coprocessor and the driver of the framework, which the radio thread keeps in its frame.
struct Radio {
    modem: Option<WifiModem<'static>>,
    events: EspSystemEventLoop,
    link: Option<RadioLink>,
    driver: Option<BlockingWifi<EspWifi<'static>>>,
}

impl Radio {
    /// Starts the coprocessor and the driver when either isn't running, and joins the network.
    ///
    /// A failed start of the coprocessor returns its error and hands its resources back, so the next join starts it again.
    /// The modem goes into the driver at its creation, so a creation that fails leaves no driver until the program starts again.
    fn join(&mut self, station: Station) -> Result<(), EspError> {
        if self.link.is_none() {
            self.link = Some(RadioLink::start()?);
            log::info!("coprocessor started");
        }
        if self.driver.is_none() {
            let modem = self
                .modem
                .take()
                .ok_or_else(EspError::from_infallible::<ESP_ERR_INVALID_STATE>)?;
            // A driver with a storage partition keeps the name and the passphrase in a namespace of its own, which a forget would leave.
            let driver = EspWifi::new(modem, self.events.clone(), None)?;
            self.driver = Some(BlockingWifi::wrap(driver, self.events.clone())?);
        }
        let driver = self
            .driver
            .as_mut()
            .ok_or_else(EspError::from_infallible::<ESP_ERR_INVALID_STATE>)?;
        if !driver.is_started()? {
            driver.set_configuration(&Configuration::Client(ClientConfiguration::default()))?;
            driver.start()?;
        }
        // A join leaves the network before, and a radio that joined none refuses the disconnect.
        if driver.is_connected()? {
            disconnect(driver)?;
        }
        // The settings carry the octets of the name, which the text of the vendored configuration can't hold.
        station.apply()?;
        driver.connect()?;
        driver.wait_netif_up()
    }

    /// Leaves the network that the radio joined.
    fn leave(&mut self) {
        if let Some(driver) = self.driver.as_mut()
            && driver.is_connected().unwrap_or(false)
            && let Err(error) = disconnect(driver)
        {
            log::warn!("wifi kept its link at a leave: {error}");
        }
    }

    /// Whether the radio still holds a joined link.
    fn holds(&self) -> bool {
        self.driver
            .as_ref()
            .is_some_and(|driver| driver.is_connected().unwrap_or(false))
    }
}

/// Carries out the orders of the port until the port drops, and reports a joined link that drops.
fn serve(parts: RadioParts, orders: &Receiver<Order>, reports: &SyncSender<(u32, WifiChange)>) {
    // The component drives the enable line by its number, and a dropped driver would reset the line under it.
    let RadioParts {
        modem,
        events,
        enable: _enable,
    } = parts;
    let mut radio = Radio {
        modem: Some(modem),
        events,
        link: None,
        driver: None,
    };
    // The number of the join whose link the thread watches.
    let mut watched = None;
    loop {
        let order = match orders.recv_timeout(WATCH) {
            Ok(order) => order,
            Err(RecvTimeoutError::Timeout) => {
                if let Some(number) = watched
                    && !radio.holds()
                {
                    watched = None;
                    report(reports, number, WifiChange::Lost);
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        watched = None;
        match order {
            Order::Join { number, station } => match radio.join(station) {
                Ok(()) => {
                    log::info!("wifi joined its network");
                    watched = Some(number);
                    report(reports, number, WifiChange::Joined);
                }
                Err(error) => {
                    log::warn!("wifi failed to join its network: {error}");
                    report(reports, number, WifiChange::Failed);
                }
            },
            Order::Leave { number } => {
                radio.leave();
                log::info!("wifi left its network after order {number}");
            }
        }
    }
}

/// Hands a change to the port, which reads it on the thread of the device tasks.
fn report(reports: &SyncSender<(u32, WifiChange)>, number: u32, change: WifiChange) {
    if reports.try_send((number, change)).is_err() {
        log::warn!("wifi change dropped, because the port took none of the earlier ones");
    }
}

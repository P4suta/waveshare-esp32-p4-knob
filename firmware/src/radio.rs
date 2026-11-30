//! The keyboard over Bluetooth Low Energy of the coprocessor, which carries the reports to one of three hosts.
//!
//! The radio of the core decides each address, pairing, bond, and link, and the thread of this adapter carries out its asks.

use crate::{
    ffi::{
        ble,
        extconn::RadioLink,
        hid::{HidDevice, Transport},
    },
    order::offer,
    store::NvsHosts,
    time,
};
use core::{
    future::pending,
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};
use device_core::{
    hid::Report,
    radio::{Advertisement, Hosts, Peer, Radio, RadioAsk, RadioEvent},
    settings::RadioHost,
};
use device_runtime::ports::{BluetoothIo, HidIo, LinkLost, StoreFault};
use embassy_time::Timer;
use esp_idf_svc::{
    bt::{
        BdAddr, Ble, BtDriver, BtStatus, BtUuid,
        ble::gap::{
            AdvConfiguration, AppearanceCategory, AuthenticationRequest, BleGapEvent, EspBleGap,
            IOCapabilities, KeyMask, SecurityConfiguration,
        },
    },
    hal::{
        cpu::Core,
        modem::BluetoothModem,
        reset::{self, ResetReason},
        task::thread::ThreadSpawnConfiguration,
    },
    nvs::EspDefaultNvsPartition,
    sys::{ESP_FAIL, EspError},
};
use p4knob_bsp::{
    link::{Dropping, LinkLevel, LinkWatch},
    order::{Held as HeldOrder, Placed},
    radio::{StartCause, pair, protected, restart_after_failed_start},
};
use std::{
    collections::VecDeque,
    ffi::CStr,
    sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, sync_channel},
    thread,
    time::Duration,
};

/// The name that hosts list.
const DEVICE_NAME: &CStr = c"P4 knob";
/// The stack of the radio thread, which starts the coprocessor and the Bluetooth host.
const STACK_BYTES: usize = 12_288;
/// The orders, the changes, and the events of the stack that wait between two parts at most.
const QUEUE: usize = 16;
/// The time between two reads of the changes of the radio thread, which bounds the delay of a change of the link.
const POLL_MILLISECONDS: u64 = 20;
/// The time between two looks for the answer of the radio thread, which bounds the delay that the wait adds to a report.
const ANSWER_POLL_MILLISECONDS: u64 = 1;
/// The longest wait for the radio thread to answer one report.
///
/// A pass of the thread advertises at most twice, and an advertising waits for the settle time and four steps of the stack.
/// The wait exceeds a pass whose steps the stack confirms at once, while a stack that confirms no step can outlast it.
const ANSWER_LIMIT: Duration = Duration::from_secs(5);
/// The time between two offers of a report that a congested stack refused.
const CONGESTION_WAIT: Duration = Duration::from_millis(10);
/// The longest time that the radio thread offers a refused report again, far below the answer limit of the port.
const CONGESTION_LIMIT: Duration = Duration::from_millis(250);
/// The time between two looks of the radio thread at the events of the input profile.
const WATCH: Duration = Duration::from_millis(10);
/// The longest wait of the radio thread for the stack to confirm one step of the advertising.
const STEP_LIMIT: Duration = Duration::from_millis(500);
/// The time between the stop of an advertising and the look for a central before the thread advertises a moved state.
///
/// The stack reports a connection to the profile after the stop of the advertising, at the first of three exchanges of the link.
/// Those are the first data, the change of encryption, and the end of the version and feature exchange.
/// Each takes a round trip of the link layer, and the time covers it by an estimate from the sources of the stack, which no device measured.
/// A central at a connection interval long enough to reach the profile after the look still meets the moved state.
const SETTLE: Duration = Duration::from_millis(500);
/// The longest wait for the input profile to start.
const PROFILE_LIMIT: Duration = Duration::from_secs(5);
/// The first and the longest wait between two failed starts of the coprocessor.
const FIRST_RETRY: Duration = Duration::from_secs(30);
const LONGEST_RETRY: Duration = Duration::from_secs(600);
/// The service of the input profile, which the advertising names.
const INPUT_SERVICE: u128 = 0x0000_1812_0000_1000_8000_0080_5F9B_34FB;
/// The advertising flags of a slot that hosts find: general discovery, without Classic Bluetooth.
const DISCOVERABLE: u8 = 0x06;
/// The advertising flags of a slot that hosts that look for a new device don't find.
const HIDDEN: u8 = 0x04;
/// The bytes of the longest key that the stack offers.
const KEY_BYTES: u8 = 16;

/// The first start of the coprocessor of the radio reached its outcome, which the status thread of the program waits for.
static SETTLED: AtomicBool = AtomicBool::new(false);
/// The number of the last report whose wait ran out in the port, which the radio thread skips unless the input profile already holds it.
///
/// The port numbers its reports from one, so the zero of the start names no report.
static ABANDONED: AtomicU32 = AtomicU32::new(0);

/// Whether the first start of the coprocessor of the radio reached its outcome or the board holds no radio.
#[must_use]
pub fn settled() -> bool {
    SETTLED.load(Ordering::Acquire)
}

type Gap = EspBleGap<'static, Ble, BtDriver<'static, Ble>>;

/// What the board hands the radio thread.
pub struct RadioParts {
    pub modem: BluetoothModem<'static>,
    pub storage: EspDefaultNvsPartition,
}

/// One call of the port, with the generation of the link that a choice or a pairing begins.
enum Order {
    Choose {
        generation: u32,
        host: RadioHost,
    },
    /// A pairing in the place of the host that the port chose last, which the order carries, so a pairing that replaced a held choice pairs that host.
    Pair {
        generation: u32,
        host: RadioHost,
    },
    /// A report with its number, which the answer of the thread carries back.
    Report {
        number: u32,
        report: Report,
    },
}

/// The keyboard over Bluetooth Low Energy, which a thread of its own starts and drives.
///
/// Each choice and pairing begins a generation, and the port drops a change of the link of an earlier generation.
/// A choice or a pairing that the full queue refused waits in the port and goes to the thread at a later read of the changes.
/// A send waits for the thread to answer whether the stack took the report, and a report without that answer counts as lost.
/// A port whose thread failed to start reports no link and holds no radio.
pub struct RadioHid {
    orders: Option<SyncSender<Order>>,
    changes: Option<Receiver<(u32, bool)>>,
    answers: Option<Receiver<(u32, bool)>>,
    generation: u32,
    /// The levels of the link that the thread reported in the present generation.
    level: LinkLevel,
    /// The changes of the link that the runtime took, with a lost report.
    watch: LinkWatch,
    /// The number of the last report that the port ordered.
    number: u32,
    /// The last choice or pairing that the full queue refused.
    held: HeldOrder<Order>,
    /// The host of the last choice, which each pairing carries to the thread.
    chosen: RadioHost,
}

impl RadioHid {
    /// Starts the radio thread on the second core, or a port without a thread for missing parts.
    #[must_use]
    pub fn start(parts: Option<RadioParts>) -> Self {
        let absent = Self {
            orders: None,
            changes: None,
            answers: None,
            generation: 0,
            level: LinkLevel::new(),
            watch: LinkWatch::new(),
            number: 0,
            held: HeldOrder::new(),
            chosen: RadioHost::First,
        };
        let Some(parts) = parts else {
            SETTLED.store(true, Ordering::Release);
            return absent;
        };
        let (orders, taken) = sync_channel(QUEUE);
        let (reports, changes) = sync_channel(QUEUE);
        let (answer, answers) = sync_channel(QUEUE);
        let pinned = ThreadSpawnConfiguration {
            pin_to_core: Some(Core::Core1),
            stack_size: STACK_BYTES,
            ..ThreadSpawnConfiguration::default()
        }
        .set();
        let spawned = thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn(move || serve(parts, &taken, &reports, &answer));
        if let Err(error) = pinned.and_then(|()| ThreadSpawnConfiguration::default().set()) {
            log::warn!("radio thread takes the default spawn settings: {error}");
        }
        match spawned {
            Ok(_) => Self {
                orders: Some(orders),
                changes: Some(changes),
                answers: Some(answers),
                ..absent
            },
            Err(error) => {
                log::warn!(
                    "radio thread failed to start, so no host takes reports over the radio: {error}"
                );
                SETTLED.store(true, Ordering::Release);
                absent
            }
        }
    }

    fn order(&self, order: Order) -> bool {
        self.orders
            .as_ref()
            .is_some_and(|orders| orders.try_send(order).is_ok())
    }

    /// Begins a generation, whose link starts down for the runtime and for the levels of the thread.
    fn begin(&mut self) -> u32 {
        self.generation = self.generation.wrapping_add(1);
        self.level = LinkLevel::new();
        self.watch = LinkWatch::new();
        self.generation
    }

    /// Hands a choice or a pairing to the thread, and holds it while the queue is full.
    fn control(&mut self, order: Order) {
        let orders = self.orders.as_ref();
        match self.held.order(order, |order| offer(orders, order)) {
            Placed::Queued => {}
            Placed::Held => log::warn!("radio order waits, because the thread is busy"),
            Placed::Dropped => log::warn!("radio thread took no order"),
        }
    }

    /// Offers the held choice or pairing to the thread again.
    fn retry(&mut self) {
        let orders = self.orders.as_ref();
        match self.held.retry(|order| offer(orders, order)) {
            Some(Placed::Queued) => log::info!("radio order reached the thread after a wait"),
            Some(Placed::Dropped) => log::warn!("radio thread took no order"),
            Some(Placed::Held) | None => {}
        }
    }

    /// Orders one report and returns whether the thread answered that the stack took it.
    ///
    /// A link that the runtime doesn't hold, a full queue, and an answer that doesn't come within the limit leave the report undelivered.
    async fn deliver(&mut self, report: Report) -> bool {
        if !self.watch.up() || !self.level.up() || self.level.downs() != self.watch.downs() {
            return false;
        }
        // The numbers skip zero, which names no report in the mark of an abandoned one.
        self.number = self.number.wrapping_add(1).max(1);
        let number = self.number;
        if !self.order(Order::Report { number, report }) {
            return false;
        }
        let Some(answers) = self.answers.as_ref() else {
            return false;
        };
        let started = time::now();
        loop {
            match answers.try_recv() {
                Ok((answered, taken)) if answered == number => return taken,
                // The answer to a report whose wait ran out never counts.
                Ok(_) => {}
                Err(TryRecvError::Empty) if time::since(started) < ANSWER_LIMIT => {
                    Timer::after_millis(ANSWER_POLL_MILLISECONDS).await;
                }
                Err(TryRecvError::Empty) => {
                    ABANDONED.store(number, Ordering::Release);
                    return false;
                }
                Err(TryRecvError::Disconnected) => return false,
            }
        }
    }
}

impl BluetoothIo for RadioHid {
    fn present(&self) -> bool {
        self.orders.is_some()
    }

    fn choose(&mut self, host: RadioHost) {
        self.chosen = host;
        let generation = self.begin();
        self.control(Order::Choose { generation, host });
    }

    fn pair(&mut self) {
        let host = self.chosen;
        let generation = self.begin();
        self.control(Order::Pair { generation, host });
    }
}

impl HidIo for RadioHid {
    async fn changed(&mut self) -> bool {
        loop {
            self.retry();
            if let Some(up) = self.watch.change(self.level.up(), self.level.downs()) {
                return up;
            }
            let Some(changes) = self.changes.as_ref() else {
                return pending().await;
            };
            match changes.try_recv() {
                Ok((generation, up)) if generation == self.generation => self.level.take(up),
                // A change of an earlier generation never counts.
                Ok(_) => {}
                Err(TryRecvError::Empty) => Timer::after_millis(POLL_MILLISECONDS).await,
                Err(TryRecvError::Disconnected) => return pending().await,
            }
        }
    }

    async fn send(&mut self, report: Report) -> Result<(), LinkLost> {
        if self.deliver(report).await {
            Ok(())
        } else {
            self.watch.lose();
            Err(LinkLost)
        }
    }
}

/// What the stack reported to the radio thread.
#[derive(Clone, Copy)]
enum Stack {
    AdvertisingStopped,
    AddressSet,
    AdvertisingConfigured,
    AdvertisingStarted,
    SecurityRequest(BdAddr),
    Authenticated {
        address: BdAddr,
        random: bool,
        success: bool,
    },
}

/// Turns one event of the stack into what the radio thread takes, or none for an event that it ignores.
///
/// The stack reports many more events than the radio takes, so the conversion picks each taken event by itself.
fn stack(event: &BleGapEvent<'_>) -> Option<Stack> {
    if let BleGapEvent::SecurityRequest { bd_addr } = event {
        return Some(Stack::SecurityRequest(*bd_addr));
    }
    if let BleGapEvent::AuthenticationComplete {
        bd_addr,
        random,
        status,
    } = event
    {
        return Some(Stack::Authenticated {
            address: *bd_addr,
            random: *random,
            success: matches!(status, BtStatus::Success),
        });
    }
    if let BleGapEvent::AdvertisingStopped(_) = event {
        return Some(Stack::AdvertisingStopped);
    }
    if let BleGapEvent::StaticRandomAddressConfigured(_) = event {
        return Some(Stack::AddressSet);
    }
    if let BleGapEvent::AdvertisingConfigured(_) = event {
        return Some(Stack::AdvertisingConfigured);
    }
    if let BleGapEvent::AdvertisingStarted(_) = event {
        return Some(Stack::AdvertisingStarted);
    }
    None
}

/// The Bluetooth host, the input profile, and the radio of the core, which the radio thread keeps in its frame.
struct Host {
    gap: Gap,
    hid: HidDevice,
    events: Receiver<Stack>,
    /// Events of the stack that arrived while the thread waited for another one.
    held: VecDeque<Stack>,
    radio: Radio,
    store: NvsHosts,
    /// The peer that asked for security last, which an answer addresses.
    peer: Option<BdAddr>,
    generation: u32,
    /// What the thread advertised last, which a connection of that advertising met.
    advertised: Option<Advertisement>,
    /// The central that the thread asked to drop, which it asks again while that central stays.
    dropping: Dropping,
}

/// What started the present run of the program, from the reset reason of the framework.
fn start_cause() -> StartCause {
    match ResetReason::get() {
        ResetReason::PowerOn => StartCause::PowerOn,
        ResetReason::ExternalPin => StartCause::Pin,
        ResetReason::Software => StartCause::Software,
        ResetReason::Panic
        | ResetReason::InterruptWatchdog
        | ResetReason::TaskWatchdog
        | ResetReason::Watchdog
        | ResetReason::Brownout
        | ResetReason::EfuseError
        | ResetReason::PowerGlitch
        | ResetReason::CPULockup => StartCause::Fault,
        ResetReason::Sdio
        | ResetReason::Unknown
        | ResetReason::DeepSleep
        | ResetReason::USBPeripheral
        | ResetReason::JTAG => StartCause::Other,
    }
}

/// Starts the coprocessor, retrying with a growing wait, and reports the outcome of the first start.
///
/// A failed first start in a run that power or the reset line began restarts the program once, as the rule of the board crate decides.
fn start_link() -> RadioLink {
    let mut wait = FIRST_RETRY;
    loop {
        match RadioLink::start() {
            Ok(link) => {
                if !SETTLED.swap(true, Ordering::AcqRel) {
                    println!("knob radio started");
                }
                return link;
            }
            Err(error) => {
                if !SETTLED.swap(true, Ordering::AcqRel) {
                    println!("knob radio failed: {error}");
                    if restart_after_failed_start(start_cause()) {
                        println!("knob radio restarts the program to start the coprocessor again");
                        reset::restart();
                    }
                }
                log::warn!(
                    "radio failed to start the coprocessor and tries again in {} s: {error}",
                    wait.as_secs()
                );
                thread::sleep(wait);
                wait = (wait * 2).min(LONGEST_RETRY);
            }
        }
    }
}

/// Keeps the bond of each slot host out of the eviction of the stack, so strangers that paired and left go first.
///
/// The stack marks a bond that it keeps, and the mark stays in its storage, so a repeated mark changes nothing.
fn protect(hosts: &Hosts) {
    for address in protected(hosts) {
        if let Err(error) = ble::protect_bond(address) {
            log::warn!("radio bond of a slot host stays open to eviction: {error}");
        }
    }
}

/// Starts the Bluetooth host and the input profile on the running coprocessor.
fn start_host(parts: RadioParts) -> Result<Host, EspError> {
    let RadioParts { modem, storage } = parts;
    let gap = EspBleGap::new(BtDriver::new(modem, Some(storage.clone()))?)?;
    let (stacked, events) = sync_channel(QUEUE);
    gap.subscribe(move |event| {
        if let Some(event) = stack(&event)
            && stacked.try_send(event).is_err()
        {
            log::warn!("radio event of the stack dropped");
        }
    })?;
    // The radio hands out no key of its own identity, so each slot address stays the identity that a host bonds.
    gap.set_security_conf(&SecurityConfiguration {
        auth_req_mode: AuthenticationRequest::SecureBonding,
        io_capabilities: IOCapabilities::NoInputNoOutput,
        initiator_key: Some(KeyMask::EncryptionKey | KeyMask::IdentityResolvingKey),
        responder_key: Some(KeyMask::EncryptionKey),
        max_key_size: Some(KEY_BYTES),
        ..SecurityConfiguration::default()
    })?;
    gap.set_device_name_cstr(DEVICE_NAME)?;
    let hid = HidDevice::start(Transport::LowEnergy, DEVICE_NAME)?;
    let started = time::now();
    while !hid.events().started() {
        if time::since(started) > PROFILE_LIMIT {
            log::warn!("radio input profile reported no start");
            break;
        }
        thread::sleep(WATCH);
    }
    let chip = ble::chip_address()?;
    let mut store = NvsHosts::open(Some(storage));
    let hosts = store.load().unwrap_or_default();
    protect(&hosts);
    Ok(Host {
        gap,
        hid,
        events,
        held: VecDeque::new(),
        radio: Radio::new(chip, hosts, RadioHost::First),
        store,
        peer: None,
        generation: 0,
        advertised: None,
        dropping: Dropping::new(),
    })
}

impl Host {
    /// Hands one report to the input profile, and offers it again while the stack refuses it and its host stays connected.
    ///
    /// A congested stack refuses a notification for a moment, or drops it and names the drop in its confirmation.
    /// The offers end at the congestion limit.
    /// A report whose wait ran out in the port goes no further, unless the profile already holds it.
    fn deliver(&self, number: u32, report: Report) -> bool {
        let started = time::now();
        loop {
            if ABANDONED.load(Ordering::Acquire) == number {
                return false;
            }
            match self.hid.report(report) {
                Ok(()) => return true,
                Err(_) if self.hid.connected() && time::since(started) < CONGESTION_LIMIT => {
                    thread::sleep(CONGESTION_WAIT);
                }
                Err(error) => {
                    log::warn!("radio report dropped: {error}");
                    return false;
                }
            }
        }
    }

    /// Takes the events of the input profile and of the stack that arrived since the last look.
    ///
    /// A connection goes before the events of the stack and a loss after them, so the security of a link falls inside that link.
    fn observe(&mut self, reports: &SyncSender<(u32, bool)>) {
        let profile = self.hid.events();
        if profile.connected() {
            self.take(RadioEvent::Connected, reports);
        }
        while let Some(event) = self
            .held
            .pop_front()
            .or_else(|| self.events.try_recv().ok())
        {
            if let Some(event) = self.stacked(event) {
                self.take(event, reports);
            }
        }
        if profile.disconnected() {
            self.take(RadioEvent::Disconnected, reports);
        }
    }

    /// Waits for one event of the stack and holds every other event that arrives first.
    fn await_event(&mut self, wanted: fn(&Stack) -> bool) -> bool {
        let started = time::now();
        while let Some(left) = STEP_LIMIT
            .checked_sub(time::since(started))
            .filter(|left| !left.is_zero())
        {
            match self.events.recv_timeout(left) {
                Ok(event) if wanted(&event) => return true,
                Ok(event) => self.held.push_back(event),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return false,
            }
        }
        false
    }

    /// Stops any advertising, sets the address of the slot, and advertises it.
    ///
    /// The radio of the core asks for an advertising only without a known central.
    /// A central that the stack holds after the stop connected to the earlier advertising, so the radio drops it, and its loss advertises again.
    /// A connection that the profile reported and the thread hasn't handed to the core met the earlier advertising too, even when its central already left.
    /// Before a moved state, the thread waits until a connection to the earlier advertising can reach the profile.
    fn advertise(
        &mut self,
        advertisement: Advertisement,
        reports: &SyncSender<(u32, bool)>,
    ) -> Result<(), EspError> {
        // A radio that doesn't advertise refuses the stop, which the change of address needs anyway.
        if self.gap.stop_advertising().is_ok() {
            self.await_event(|event| matches!(event, Stack::AdvertisingStopped));
        }
        if self
            .advertised
            .is_some_and(|earlier| earlier != advertisement)
        {
            thread::sleep(SETTLE);
        }
        if self.hid.met() {
            self.take(RadioEvent::StaleCentral, reports);
            return Ok(());
        }
        ble::set_static_address(advertisement.address)?;
        self.await_event(|event| matches!(event, Stack::AddressSet));
        self.gap.set_adv_conf(&AdvConfiguration {
            include_name: true,
            include_txpower: true,
            appearance: AppearanceCategory::HumanInterfaceDevice,
            service_uuid: Some(BtUuid::uuid128(INPUT_SERVICE)),
            flag: if advertisement.discoverable {
                DISCOVERABLE
            } else {
                HIDDEN
            },
            ..AdvConfiguration::default()
        })?;
        self.await_event(|event| matches!(event, Stack::AdvertisingConfigured));
        ble::advertise()?;
        self.await_event(|event| matches!(event, Stack::AdvertisingStarted));
        self.advertised = Some(advertisement);
        Ok(())
    }

    /// Carries out the asks of one event of the radio of the core, in order.
    fn take(&mut self, event: RadioEvent, reports: &SyncSender<(u32, bool)>) {
        let asks = self.radio.take(event);
        self.carry(asks.as_slice(), reports);
    }

    /// Carries out asks of the radio of the core, in order.
    fn carry(&mut self, asks: &[RadioAsk], reports: &SyncSender<(u32, bool)>) {
        for ask in asks {
            let done = match *ask {
                RadioAsk::Disconnect => match self.hid.central() {
                    Some(central) => {
                        self.dropping.ask(central, time::now());
                        self.gap.disconnect(central.into())
                    }
                    None => Ok(()),
                },
                RadioAsk::Advertise(advertisement) => self.advertise(advertisement, reports),
                RadioAsk::Accept(accept) => match self.peer {
                    Some(peer) => self.gap.security_rsp(peer, accept),
                    None => Ok(()),
                },
                RadioAsk::Keep(hosts) => self.keep(&hosts),
                RadioAsk::Forget(peer) => ble::forget_bond(peer.address),
                RadioAsk::Link(up) => {
                    if reports.try_send((self.generation, up)).is_err() {
                        log::warn!("radio change of the link dropped");
                    }
                    Ok(())
                }
            };
            if let Err(error) = done {
                log::warn!("radio step failed: {error}");
            }
        }
    }

    /// Asks again to drop a central that stayed a second after the last ask, because the stack or the controller can miss an ask.
    fn drop_again(&mut self) {
        if let Some(central) = self.dropping.due(self.hid.central(), time::now()) {
            log::info!("radio asks again to drop a central that stayed");
            if let Err(error) = self.gap.disconnect(central.into()) {
                log::warn!("radio step failed: {error}");
            }
        }
    }

    fn keep(&mut self, hosts: &Hosts) -> Result<(), EspError> {
        protect(hosts);
        self.store
            .save(hosts)
            .map_err(|StoreFault| EspError::from_infallible::<ESP_FAIL>())
    }

    /// Turns one event of the stack into an event of the radio of the core.
    fn stacked(&mut self, event: Stack) -> Option<RadioEvent> {
        match event {
            Stack::SecurityRequest(peer) => {
                log::info!("radio security request of {peer}");
                self.peer = Some(peer);
                Some(RadioEvent::SecurityRequest)
            }
            Stack::Authenticated {
                address,
                random,
                success,
            } => Some(if success {
                log::info!("radio security of {address}, random {random}");
                RadioEvent::Secured(Peer {
                    random,
                    address: address.into(),
                })
            } else {
                log::info!("radio security of {address} failed, random {random}");
                RadioEvent::Unsecured
            }),
            Stack::AdvertisingStopped
            | Stack::AddressSet
            | Stack::AdvertisingConfigured
            | Stack::AdvertisingStarted => None,
        }
    }
}

/// Starts the coprocessor and the host, then carries out the orders of the port and the events of the stack until the port drops.
///
/// The thread answers each report with whether the input profile took it.
fn serve(
    parts: RadioParts,
    orders: &Receiver<Order>,
    reports: &SyncSender<(u32, bool)>,
    answers: &SyncSender<(u32, bool)>,
) {
    let _link = start_link();
    let mut host = match start_host(parts) {
        Ok(host) => host,
        Err(error) => {
            log::warn!(
                "radio failed to start the Bluetooth host, so no host takes reports over the radio: {error}"
            );
            return;
        }
    };
    // The radio of the core waits for the first choice of the runtime, which advertises the stored slot.
    loop {
        let order = orders.recv_timeout(WATCH);
        // The events that arrived go first, so an order acts on the link as it stands.
        host.observe(reports);
        host.drop_again();
        match order {
            Ok(Order::Choose {
                generation,
                host: chosen,
            }) => {
                host.generation = generation;
                host.take(RadioEvent::Choose(chosen), reports);
            }
            Ok(Order::Pair {
                generation,
                host: chosen,
            }) => {
                host.generation = generation;
                let steps = pair(&mut host.radio, chosen);
                host.carry(steps.as_slice(), reports);
            }
            Ok(Order::Report { number, report }) => {
                let taken = host.deliver(number, report);
                if answers.try_send((number, taken)).is_err() {
                    log::warn!("radio answer to report {number} dropped");
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

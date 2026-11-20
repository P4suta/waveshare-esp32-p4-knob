//! The client of the broker for Home Assistant behind the Message Queuing Telemetry Transport (MQTT) client of the framework, which a thread of its own drives.

use crate::order::offer;
use core::future::pending;
use device_core::mqtt::{Status, UNAVAILABLE};
use device_runtime::ports::{BrokerChange, BrokerFault, BrokerIo, Connection, Delivery, Publish};
use embassy_time::Timer;
use esp_idf_svc::{
    hal::{cpu::Core, task::thread::ThreadSpawnConfiguration},
    mqtt::client::{EspMqttClient, EventPayload, LwtConfiguration, MqttClientConfiguration, QoS},
};
use p4knob_bsp::order::{Held as HeldOrder, Placed};
use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, sync_channel},
    thread,
    time::Duration,
};

/// The stack of the broker thread, which subscribes and publishes through the client of the framework.
const STACK_BYTES: usize = 8_192;
/// The orders, the reports of the client, and the changes that wait between the port and the thread at most.
const QUEUE: usize = 8;
/// The time between two reads of the changes of the thread, which bounds the delay of a change of the client.
const POLL_MILLISECONDS: u64 = 50;
/// The longest wait of the thread for an order before it reads the reports of the client.
const WAIT: Duration = Duration::from_millis(50);

/// What a start hands the thread: the fields of the broker and the topics of the knob, without a debug form.
struct Start {
    number: u32,
    url: String,
    client: String,
    user: Option<String>,
    password: Option<String>,
    will: String,
    status: String,
}

/// One call of the port, in the order of the calls.
enum Order {
    Start(Start),
    Stop,
    Publish {
        topic: String,
        payload: Vec<u8>,
        qos: QoS,
        retain: bool,
    },
}

/// What the callback of a client reports to the thread, with the number of the start of that client.
#[derive(Clone, Copy)]
enum Heard {
    Connected(u32),
    Disconnected(u32),
    Assistant(u32, Status),
}

impl Heard {
    const fn number(self) -> u32 {
        match self {
            Self::Connected(number) | Self::Disconnected(number) | Self::Assistant(number, _) => {
                number
            }
        }
    }
}

/// The client of the framework that the thread holds, with the number of its start, the status topic, and the topic of its `will` message.
struct Held {
    client: EspMqttClient<'static>,
    number: u32,
    status: String,
    will: String,
    /// The client reported a connection and no end since.
    connected: bool,
}

/// The client of the broker, which a thread of its own starts, stops, and drives.
///
/// Each change carries the number of its start, and the port drops a change of an earlier start or of a start before a stop.
/// A start or a stop that the full queue refused waits in the port and goes to the thread at a later read of the changes.
/// A port whose thread failed to start refuses each message and reports nothing.
pub struct EspBroker {
    chip: [u8; 6],
    orders: Option<SyncSender<Order>>,
    changes: Option<Receiver<(u32, BrokerChange)>>,
    /// The number of the last start or stop.
    number: u32,
    /// The client of the last start reported a connection and no end since.
    connected: bool,
    /// The last start or stop that the full queue refused.
    held: HeldOrder<Order>,
}

impl EspBroker {
    /// Starts the broker thread for a board whose chip holds this address.
    #[must_use]
    pub fn start(chip: [u8; 6]) -> Self {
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
            .spawn(move || serve(&taken, &reports));
        if let Err(error) = pinned.and_then(|()| ThreadSpawnConfiguration::default().set()) {
            log::warn!("broker thread takes the default spawn settings: {error}");
        }
        let started = match spawned {
            Ok(_) => Some((orders, changes)),
            Err(error) => {
                log::warn!("broker thread failed to start, so the dial reaches no broker: {error}");
                None
            }
        };
        let (orders, changes) = started.unzip();
        Self {
            chip,
            orders,
            changes,
            number: 0,
            connected: false,
            held: HeldOrder::new(),
        }
    }

    /// Hands a start or a stop to the thread, and holds it while the queue is full.
    fn control(&mut self, order: Order) {
        let orders = self.orders.as_ref();
        match self.held.order(order, |order| offer(orders, order)) {
            Placed::Queued => {}
            Placed::Held => log::warn!("broker order waits, because the thread is busy"),
            Placed::Dropped => log::warn!("broker thread took no order"),
        }
    }

    /// Offers the held start or stop to the thread again.
    fn retry(&mut self) {
        let orders = self.orders.as_ref();
        match self.held.retry(|order| offer(orders, order)) {
            Some(Placed::Queued) => log::info!("broker order reached the thread after a wait"),
            Some(Placed::Dropped) => log::warn!("broker thread took no order"),
            Some(Placed::Held) | None => {}
        }
    }
}

impl BrokerIo for EspBroker {
    fn chip(&self) -> [u8; 6] {
        self.chip
    }

    fn start(&mut self, connection: &Connection<'_>) {
        self.number = self.number.wrapping_add(1);
        self.connected = false;
        let fields = &connection.broker;
        log::info!(
            "broker client starts host={} port={} user={:?} password={:?}",
            fields.host.len(),
            fields.port,
            fields.user.map(str::len),
            fields.password.map(str::len)
        );
        self.control(Order::Start(Start {
            number: self.number,
            url: format!("mqtt://{}:{}", fields.host, fields.port),
            client: connection.client.to_owned(),
            user: fields.user.map(str::to_owned),
            password: fields.password.map(str::to_owned),
            will: connection.will.to_owned(),
            status: connection.status.to_owned(),
        }));
    }

    fn stop(&mut self) {
        self.number = self.number.wrapping_add(1);
        self.connected = false;
        self.control(Order::Stop);
    }

    fn publish(&mut self, message: &Publish<'_>) -> Result<(), BrokerFault> {
        if !self.connected {
            return Err(BrokerFault);
        }
        let qos = match message.delivery {
            Delivery::AtMostOnce => QoS::AtMostOnce,
            Delivery::AtLeastOnce => QoS::AtLeastOnce,
        };
        self.orders
            .as_ref()
            .ok_or(BrokerFault)?
            .try_send(Order::Publish {
                topic: message.topic.to_owned(),
                payload: message.payload.to_vec(),
                qos,
                retain: message.retain,
            })
            .map_err(|_| BrokerFault)
    }

    async fn changed(&mut self) -> BrokerChange {
        loop {
            self.retry();
            let Some(changes) = self.changes.as_ref() else {
                return pending().await;
            };
            match changes.try_recv() {
                Ok((number, change)) if number == self.number => {
                    match change {
                        BrokerChange::Connected => self.connected = true,
                        BrokerChange::Disconnected => self.connected = false,
                        BrokerChange::Assistant(_) => {}
                    }
                    return change;
                }
                // A change of an earlier start or of a start before a stop never counts.
                Ok(_) => {}
                Err(TryRecvError::Empty) => Timer::after_millis(POLL_MILLISECONDS).await,
                Err(TryRecvError::Disconnected) => return pending().await,
            }
        }
    }
}

/// Carries out each order as it arrives and passes the reports of the client of the last start to the port.
///
/// The thread subscribes to the status topic at each connection before it reports the connection, so the subscription waits on this thread and never on the tasks.
fn serve(orders: &Receiver<Order>, changes: &SyncSender<(u32, BrokerChange)>) {
    let (reporter, heard) = sync_channel(QUEUE);
    let mut held: Option<Held> = None;
    loop {
        match orders.recv_timeout(WAIT) {
            Ok(Order::Start(start)) => {
                // The client before ends first, so two clients never hold the node at once.
                end(held.take());
                held = connect(start, &reporter);
            }
            Ok(Order::Stop) => end(held.take()),
            Ok(Order::Publish {
                topic,
                payload,
                qos,
                retain,
            }) => {
                if let Some(Held { client, .. }) = held.as_mut()
                    && let Err(error) = client.publish(&topic, qos, retain, &payload)
                {
                    log::warn!("broker client took no message: {error}");
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                end(held.take());
                return;
            }
        }
        while let Ok(report) = heard.try_recv() {
            let Some(current) = held.as_mut() else {
                continue;
            };
            // A report of a client that a later start or a stop ended never counts.
            if Heard::number(report) != current.number {
                continue;
            }
            let change = match report {
                Heard::Connected(number) => {
                    current.connected = true;
                    if let Err(error) = current.client.subscribe(&current.status, QoS::AtMostOnce) {
                        log::warn!("broker client took no subscription: {error}");
                    }
                    (number, BrokerChange::Connected)
                }
                Heard::Disconnected(number) => {
                    current.connected = false;
                    (number, BrokerChange::Disconnected)
                }
                Heard::Assistant(number, status) => (number, BrokerChange::Assistant(status)),
            };
            if changes.try_send(change).is_err() {
                log::warn!("broker port took no change");
            }
        }
    }
}

/// Drops a client, after the retained `offline` of its `will` message while it holds a connection.
///
/// The drop ends the connection with a clean disconnect, on which the broker discards the `will` message.
fn end(held: Option<Held>) {
    let Some(mut held) = held else {
        return;
    };
    if held.connected
        && let Err(error) =
            held.client
                .publish(&held.will, QoS::AtLeastOnce, true, UNAVAILABLE.as_bytes())
    {
        log::warn!("broker client took no last word: {error}");
    }
}

/// Starts a client of the framework whose broker publishes a retained `offline` for it, and wipes the copy of the password once the framework holds its own.
fn connect(start: Start, reporter: &SyncSender<Heard>) -> Option<Held> {
    let Start {
        number,
        url,
        client,
        user,
        password,
        will,
        status,
    } = start;
    let made = {
        let configuration = MqttClientConfiguration {
            client_id: Some(&client),
            username: user.as_deref(),
            password: password.as_deref(),
            lwt: Some(LwtConfiguration {
                topic: &will,
                payload: UNAVAILABLE.as_bytes(),
                qos: QoS::AtLeastOnce,
                retain: true,
            }),
            ..MqttClientConfiguration::default()
        };
        let reports = reporter.clone();
        let topic = status.clone();
        EspMqttClient::new_cb(&url, &configuration, move |event| {
            let report = match event.payload() {
                EventPayload::Connected(_) => Some(Heard::Connected(number)),
                EventPayload::Disconnected => Some(Heard::Disconnected(number)),
                EventPayload::Received {
                    topic: Some(received),
                    data,
                    ..
                } if received == topic => {
                    Status::parse(data).map(|status| Heard::Assistant(number, status))
                }
                EventPayload::BeforeConnect
                | EventPayload::Subscribed(_)
                | EventPayload::Unsubscribed(_)
                | EventPayload::Published(_)
                | EventPayload::Received { .. }
                | EventPayload::Deleted(_)
                | EventPayload::Error(_) => None,
            };
            if let Some(report) = report
                && reports.try_send(report).is_err()
            {
                log::warn!("broker thread took no report of the client");
            }
        })
    };
    if let Some(password) = password {
        password.into_bytes().fill(0);
    }
    match made {
        Ok(client) => Some(Held {
            client,
            number,
            status,
            will,
            connected: false,
        }),
        Err(error) => {
            log::warn!("broker client failed to start: {error}");
            None
        }
    }
}

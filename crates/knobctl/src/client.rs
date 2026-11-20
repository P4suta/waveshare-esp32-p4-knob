//! The host side of the host link: one request at a time, and the answer that belongs to it.

use device_core::{
    broker::{self, Broker},
    host::Dial,
    wifi::{self, Credentials},
};
use host_link::{
    FRAME_CAPACITY,
    frame::{self, Decoder, Feed},
    message::{
        self, BrokerRecord, CredentialsRecord, DialLabel, GAUGE_LABEL_LIMIT, GAUGES_LIMIT, Gauge,
        GaugeList, ImageChunk, Kind, Level, Message, PAYLOAD_CAPACITY, Refusal, Slot,
    },
};
use std::{collections::VecDeque, fmt, io, time::Duration};

/// A byte channel to the device.
pub trait Transport {
    /// Sends the bytes to the device.
    ///
    /// # Errors
    ///
    /// Returns the error of the channel.
    fn send(&mut self, bytes: &[u8]) -> io::Result<()>;

    /// Waits up to `wait` for bytes from the device and returns how many arrived, which is zero after the wait.
    ///
    /// # Errors
    ///
    /// Returns the error of the channel.
    fn receive(&mut self, buffer: &mut [u8], wait: Duration) -> io::Result<usize>;
}

/// What the device said, with the variable fields that it owns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Welcome {
        active: u8,
        filled: [bool; Slot::COUNT as usize],
        firmware: String,
    },
    Record {
        slot: u8,
        record: Vec<u8>,
    },
    Action {
        id: u16,
    },
    Written {
        slot: u8,
    },
    Refused {
        kind: Kind,
        reason: Refusal,
    },
    /// The device keeps the credentials that the host handed it.
    Kept,
    /// The device keeps no credentials.
    Forgotten,
    /// The device opened an update.
    Opened,
    /// The device wrote a chunk, and the image holds this many bytes.
    Taken {
        end: u32,
    },
    /// The device took the whole image and starts it.
    Updated,
    /// The device took the dial, which shows in place of the view of the layer.
    Shown,
    /// A detent turned the dial, which now holds this value.
    Turned {
        clockwise: bool,
        value: i16,
    },
    /// A tap or the `BOOT` key pressed the dial at this value.
    Tapped {
        value: i16,
    },
    /// The `PWR` key closed the dial.
    Closed,
}

/// Why a request got no answer that it expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientFault {
    /// The channel failed with an error of this sort.
    Channel(io::ErrorKind),
    /// The device gave no answer within the wait.
    Silent,
    /// The device refused the request.
    Refused(Refusal),
    /// The slot is outside the slots of the device.
    Slot(u8),
    /// The record or the chunk is empty or too long for one message.
    Record,
}

impl fmt::Display for ClientFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Channel(kind) => write!(formatter, "the channel failed: {kind}"),
            Self::Silent => formatter.write_str("the device gave no answer"),
            Self::Refused(reason) => {
                write!(formatter, "the device refused the request: {reason:?}")
            }
            Self::Slot(slot) => write!(formatter, "slot {slot} is outside the slots of the device"),
            Self::Record => formatter.write_str("the record doesn't fit one message"),
        }
    }
}

impl std::error::Error for ClientFault {}

impl From<io::Error> for ClientFault {
    fn from(error: io::Error) -> Self {
        Self::Channel(error.kind())
    }
}

/// The greeting answer of the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Welcome {
    pub active: u8,
    pub filled: [bool; Slot::COUNT as usize],
    pub firmware: String,
}

/// How long a request waits for its answer.
const ANSWER_WAIT: Duration = Duration::from_secs(2);
/// How long one receive of the channel waits.
const RECEIVE_WAIT: Duration = Duration::from_millis(100);

/// The client of the host link over one transport.
pub struct Client<T> {
    transport: T,
    /// The bytes since the last zero, which end in a frame.
    pending: Vec<u8>,
    /// The answers that arrived and no call took yet.
    answers: VecDeque<Answer>,
    /// The host actions that arrived while a request waited.
    actions: VecDeque<u16>,
    /// The turns, taps, and closes of the dial that arrived while a request waited.
    dial_events: VecDeque<Answer>,
}

fn owned(message: Message<'_>) -> Answer {
    match message {
        Message::Welcome {
            active,
            filled,
            firmware,
        } => Answer::Welcome {
            active: active.index(),
            filled,
            firmware: firmware.escape_ascii().to_string(),
        },
        Message::Record { slot, record } => Answer::Record {
            slot: slot.index(),
            record: record.to_vec(),
        },
        Message::Action { id } => Answer::Action { id },
        Message::Written { slot } => Answer::Written { slot: slot.index() },
        Message::Refused { kind, reason } => Answer::Refused { kind, reason },
        Message::Kept => Answer::Kept,
        Message::Forgotten => Answer::Forgotten,
        Message::Opened => Answer::Opened,
        Message::Taken { end } => Answer::Taken { end },
        Message::Updated => Answer::Updated,
        Message::Shown => Answer::Shown,
        Message::Turned { clockwise, value } => Answer::Turned { clockwise, value },
        Message::Tapped { value } => Answer::Tapped { value },
        Message::Closed => Answer::Closed,
        Message::Hello
        | Message::Select { .. }
        | Message::Write { .. }
        | Message::Read { .. }
        | Message::Volume { .. }
        | Message::Time { .. }
        | Message::Credentials { .. }
        | Message::Forget
        | Message::Broker { .. }
        | Message::ForgetBroker
        | Message::Update { .. }
        | Message::Chunk { .. }
        | Message::Finish
        | Message::Dial { .. }
        | Message::Set { .. }
        | Message::Close
        | Message::Gauges { .. } => Answer::Refused {
            kind: message.kind(),
            reason: Refusal::Unexpected,
        },
    }
}

impl<T: Transport> Client<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            pending: Vec::new(),
            answers: VecDeque::new(),
            actions: VecDeque::new(),
            dial_events: VecDeque::new(),
        }
    }

    /// Gives back the transport.
    pub fn into_transport(self) -> T {
        self.transport
    }

    /// Sends one message in a frame.
    ///
    /// # Errors
    ///
    /// Returns a fault when the message has no frame or the channel fails.
    pub fn send(&mut self, message: &Message<'_>) -> Result<(), ClientFault> {
        let mut payload = vec![0; PAYLOAD_CAPACITY];
        let length = message
            .encode(&mut payload)
            .map_err(|_| ClientFault::Record)?;
        let mut out = vec![0; FRAME_CAPACITY];
        let framed = frame::encode(payload.get(..length).unwrap_or_default(), &mut out)
            .map_err(|_| ClientFault::Record)?;
        self.transport.send(out.get(..framed).unwrap_or_default())?;
        Ok(())
    }

    /// Waits up to `wait` for the next answer of the device.
    ///
    /// # Errors
    ///
    /// Returns a fault when the channel fails.
    pub fn next_answer(&mut self, wait: Duration) -> Result<Option<Answer>, ClientFault> {
        let mut waited = Duration::ZERO;
        let mut bytes = [0; 64];
        loop {
            if let Some(answer) = self.answers.pop_front() {
                return Ok(Some(answer));
            }
            if waited >= wait {
                return Ok(None);
            }
            let slice = RECEIVE_WAIT.min(wait);
            let count = self.transport.receive(&mut bytes, slice)?;
            if count == 0 {
                waited += slice;
            }
            for &byte in bytes.get(..count).unwrap_or_default() {
                self.take(byte);
            }
        }
    }

    /// Collects one byte, and decodes the frame that a zero ends.
    ///
    /// The bytes of a frame that outgrows the longest frame drop up to the next zero.
    fn take(&mut self, byte: u8) {
        self.pending.push(byte);
        if byte != 0 {
            if self.pending.len() > FRAME_CAPACITY {
                self.pending.clear();
            }
            return;
        }
        let stream = core::mem::take(&mut self.pending);
        let mut buffer = vec![0; FRAME_CAPACITY];
        let mut decoder = Decoder::new(&mut buffer);
        for &byte in &stream {
            if let Feed::Frame(payload) = decoder.feed(byte)
                && let Ok(message) = message::decode(payload)
            {
                self.answers.push_back(owned(message));
            }
        }
    }

    /// Waits for the answer to a request of a kind and keeps the host actions and the events of the dial that arrive before it.
    ///
    /// An answer to a request of another kind belongs to an earlier request that waited too short, so it drops.
    fn answer(&mut self, request: Kind) -> Result<Answer, ClientFault> {
        loop {
            match self.next_answer(ANSWER_WAIT)? {
                None => return Err(ClientFault::Silent),
                Some(Answer::Action { id }) => self.actions.push_back(id),
                Some(Answer::Refused { kind, reason }) if kind == request => {
                    return Err(ClientFault::Refused(reason));
                }
                Some(answer @ Answer::Welcome { .. }) if request == Kind::Hello => {
                    return Ok(answer);
                }
                Some(answer @ Answer::Record { .. }) if request == Kind::Read => return Ok(answer),
                Some(answer @ Answer::Written { .. }) if request == Kind::Write => {
                    return Ok(answer);
                }
                Some(Answer::Kept) if matches!(request, Kind::Credentials | Kind::Broker) => {
                    return Ok(Answer::Kept);
                }
                Some(Answer::Forgotten) if matches!(request, Kind::Forget | Kind::ForgetBroker) => {
                    return Ok(Answer::Forgotten);
                }
                Some(Answer::Opened) if request == Kind::Update => return Ok(Answer::Opened),
                Some(answer @ Answer::Taken { .. }) if request == Kind::Chunk => return Ok(answer),
                Some(Answer::Updated) if request == Kind::Finish => return Ok(Answer::Updated),
                Some(Answer::Shown) if request == Kind::Dial => return Ok(Answer::Shown),
                Some(event @ (Answer::Turned { .. } | Answer::Tapped { .. } | Answer::Closed)) => {
                    self.dial_events.push_back(event);
                }
                Some(
                    Answer::Welcome { .. }
                    | Answer::Record { .. }
                    | Answer::Written { .. }
                    | Answer::Refused { .. }
                    | Answer::Kept
                    | Answer::Forgotten
                    | Answer::Opened
                    | Answer::Taken { .. }
                    | Answer::Updated
                    | Answer::Shown,
                ) => {}
            }
        }
    }

    /// Takes the oldest host action that arrived while a request waited.
    pub fn take_action(&mut self) -> Option<u16> {
        self.actions.pop_front()
    }

    /// Greets the device.
    ///
    /// # Errors
    ///
    /// Returns a fault when the device gives no welcome.
    pub fn hello(&mut self) -> Result<Welcome, ClientFault> {
        self.forget_stale();
        self.send(&Message::Hello)?;
        match self.answer(Kind::Hello)? {
            Answer::Welcome {
                active,
                filled,
                firmware,
            } => Ok(Welcome {
                active,
                filled,
                firmware,
            }),
            Answer::Record { .. }
            | Answer::Action { .. }
            | Answer::Written { .. }
            | Answer::Refused { .. }
            | Answer::Kept
            | Answer::Forgotten
            | Answer::Opened
            | Answer::Taken { .. }
            | Answer::Updated
            | Answer::Shown
            | Answer::Turned { .. }
            | Answer::Tapped { .. }
            | Answer::Closed => Err(ClientFault::Refused(Refusal::Unexpected)),
        }
    }

    /// Selects the profile in a slot, and the next greeting names it as active.
    ///
    /// # Errors
    ///
    /// Returns a fault for a slot outside the device and for a slot that the device refuses.
    pub fn select(&mut self, slot: u8) -> Result<(), ClientFault> {
        let slot = Slot::new(slot).ok_or(ClientFault::Slot(slot))?;
        self.forget_stale();
        self.send(&Message::Select { slot })?;
        self.send(&Message::Hello)?;
        let mut refusal = None;
        loop {
            match self.next_answer(ANSWER_WAIT)? {
                None => return Err(ClientFault::Silent),
                Some(Answer::Action { id }) => self.actions.push_back(id),
                Some(Answer::Refused { reason, .. }) => refusal = Some(reason),
                Some(Answer::Welcome { active, .. }) => {
                    return match refusal {
                        Some(reason) => Err(ClientFault::Refused(reason)),
                        None if active == slot.index() => Ok(()),
                        None => Err(ClientFault::Refused(Refusal::Slot)),
                    };
                }
                Some(
                    Answer::Record { .. }
                    | Answer::Written { .. }
                    | Answer::Kept
                    | Answer::Forgotten
                    | Answer::Opened
                    | Answer::Taken { .. }
                    | Answer::Updated
                    | Answer::Shown
                    | Answer::Turned { .. }
                    | Answer::Tapped { .. }
                    | Answer::Closed,
                ) => {}
            }
        }
    }

    /// Keeps the host actions that arrived before a request and drops every other answer, which belongs to an earlier request.
    fn forget_stale(&mut self) {
        while let Some(answer) = self.answers.pop_front() {
            if let Answer::Action { id } = answer {
                self.actions.push_back(id);
            }
        }
    }

    /// Reads the profile record in a slot.
    ///
    /// # Errors
    ///
    /// Returns a fault for a slot outside the device and for an empty slot.
    pub fn read(&mut self, slot: u8) -> Result<Vec<u8>, ClientFault> {
        let slot = Slot::new(slot).ok_or(ClientFault::Slot(slot))?;
        self.forget_stale();
        self.send(&Message::Read { slot })?;
        match self.answer(Kind::Read)? {
            Answer::Record { record, .. } => Ok(record),
            Answer::Welcome { .. }
            | Answer::Action { .. }
            | Answer::Written { .. }
            | Answer::Refused { .. }
            | Answer::Kept
            | Answer::Forgotten
            | Answer::Opened
            | Answer::Taken { .. }
            | Answer::Updated
            | Answer::Shown
            | Answer::Turned { .. }
            | Answer::Tapped { .. }
            | Answer::Closed => Err(ClientFault::Refused(Refusal::Unexpected)),
        }
    }

    /// Writes a profile record into a slot, after which the device starts again.
    ///
    /// # Errors
    ///
    /// Returns a fault for a slot outside the device, a record that the device refuses, and a missing confirmation.
    pub fn write(&mut self, slot: u8, record: &[u8]) -> Result<(), ClientFault> {
        let slot = Slot::new(slot).ok_or(ClientFault::Slot(slot))?;
        self.forget_stale();
        self.send(&Message::Write { slot, record })?;
        match self.answer(Kind::Write)? {
            Answer::Written { .. } => Ok(()),
            Answer::Welcome { .. }
            | Answer::Record { .. }
            | Answer::Action { .. }
            | Answer::Refused { .. }
            | Answer::Kept
            | Answer::Forgotten
            | Answer::Opened
            | Answer::Taken { .. }
            | Answer::Updated
            | Answer::Shown
            | Answer::Turned { .. }
            | Answer::Tapped { .. }
            | Answer::Closed => Err(ClientFault::Refused(Refusal::Unexpected)),
        }
    }

    /// Hands the device the credentials of one Wi-Fi network, which it keeps in place of the ones before.
    ///
    /// The record holds the passphrase as given, so it lives in this call and no answer or fault holds it.
    ///
    /// # Errors
    ///
    /// Returns a fault for credentials that the device refuses and for a missing confirmation.
    pub fn keep_credentials(&mut self, credentials: &Credentials) -> Result<(), ClientFault> {
        let mut record = [0; wifi::RECORD_CAPACITY];
        let length = wifi::encode(credentials, &mut record).map_err(|_| ClientFault::Record)?;
        let record = record
            .get(..length)
            .and_then(CredentialsRecord::new)
            .ok_or(ClientFault::Record)?;
        self.forget_stale();
        self.send(&Message::Credentials { record })?;
        match self.answer(Kind::Credentials)? {
            Answer::Kept => Ok(()),
            Answer::Welcome { .. }
            | Answer::Record { .. }
            | Answer::Action { .. }
            | Answer::Written { .. }
            | Answer::Refused { .. }
            | Answer::Forgotten
            | Answer::Opened
            | Answer::Taken { .. }
            | Answer::Updated
            | Answer::Shown
            | Answer::Turned { .. }
            | Answer::Tapped { .. }
            | Answer::Closed => Err(ClientFault::Refused(Refusal::Unexpected)),
        }
    }

    /// Asks the device to forget the credentials that it keeps.
    ///
    /// # Errors
    ///
    /// Returns a fault when the device refuses and for a missing confirmation.
    pub fn forget_credentials(&mut self) -> Result<(), ClientFault> {
        self.forget_stale();
        self.send(&Message::Forget)?;
        match self.answer(Kind::Forget)? {
            Answer::Forgotten => Ok(()),
            Answer::Welcome { .. }
            | Answer::Record { .. }
            | Answer::Action { .. }
            | Answer::Written { .. }
            | Answer::Refused { .. }
            | Answer::Kept
            | Answer::Opened
            | Answer::Taken { .. }
            | Answer::Updated
            | Answer::Shown
            | Answer::Turned { .. }
            | Answer::Tapped { .. }
            | Answer::Closed => Err(ClientFault::Refused(Refusal::Unexpected)),
        }
    }

    /// Hands the device the broker for Home Assistant, which it keeps in place of the one before.
    ///
    /// The record holds the host and the password as given, so it lives in this call and no answer or fault holds it.
    ///
    /// # Errors
    ///
    /// Returns a fault for a broker that the device refuses and for a missing confirmation.
    pub fn keep_broker(&mut self, kept: &Broker) -> Result<(), ClientFault> {
        let mut record = [0; broker::RECORD_CAPACITY];
        let sent = broker::encode(kept, &mut record)
            .map_err(|_| ClientFault::Record)
            .and_then(|length| {
                let record = record
                    .get(..length)
                    .and_then(BrokerRecord::new)
                    .ok_or(ClientFault::Record)?;
                self.forget_stale();
                self.send(&Message::Broker { record })
            });
        record.fill(0);
        sent?;
        match self.answer(Kind::Broker)? {
            Answer::Kept => Ok(()),
            Answer::Welcome { .. }
            | Answer::Record { .. }
            | Answer::Action { .. }
            | Answer::Written { .. }
            | Answer::Refused { .. }
            | Answer::Forgotten
            | Answer::Opened
            | Answer::Taken { .. }
            | Answer::Updated
            | Answer::Shown
            | Answer::Turned { .. }
            | Answer::Tapped { .. }
            | Answer::Closed => Err(ClientFault::Refused(Refusal::Unexpected)),
        }
    }

    /// Asks the device to forget the broker that it keeps.
    ///
    /// # Errors
    ///
    /// Returns a fault when the store of the device refuses or no confirmation comes.
    pub fn forget_broker(&mut self) -> Result<(), ClientFault> {
        self.forget_stale();
        self.send(&Message::ForgetBroker)?;
        match self.answer(Kind::ForgetBroker)? {
            Answer::Forgotten => Ok(()),
            Answer::Welcome { .. }
            | Answer::Record { .. }
            | Answer::Action { .. }
            | Answer::Written { .. }
            | Answer::Refused { .. }
            | Answer::Kept
            | Answer::Opened
            | Answer::Taken { .. }
            | Answer::Updated
            | Answer::Shown
            | Answer::Turned { .. }
            | Answer::Tapped { .. }
            | Answer::Closed => Err(ClientFault::Refused(Refusal::Unexpected)),
        }
    }

    /// Opens an update of an image of `length` bytes on the device.
    ///
    /// # Errors
    ///
    /// Returns a fault when the device refuses the update or gives no answer.
    pub fn open_update(&mut self, length: u32) -> Result<(), ClientFault> {
        self.forget_stale();
        self.send(&Message::Update { length })?;
        match self.answer(Kind::Update)? {
            Answer::Opened => Ok(()),
            Answer::Welcome { .. }
            | Answer::Record { .. }
            | Answer::Action { .. }
            | Answer::Written { .. }
            | Answer::Refused { .. }
            | Answer::Kept
            | Answer::Forgotten
            | Answer::Taken { .. }
            | Answer::Updated
            | Answer::Shown
            | Answer::Turned { .. }
            | Answer::Tapped { .. }
            | Answer::Closed => Err(ClientFault::Refused(Refusal::Unexpected)),
        }
    }

    /// Sends the bytes of the image that start at an offset.
    ///
    /// A confirmation of another end belongs to an earlier chunk that waited too short, so it drops.
    ///
    /// # Errors
    ///
    /// Returns a fault for a chunk that no message holds, a chunk that the device refuses, and a missing confirmation.
    pub fn send_chunk(&mut self, offset: u32, bytes: &[u8]) -> Result<(), ClientFault> {
        let end = u32::try_from(bytes.len())
            .ok()
            .and_then(|length| offset.checked_add(length))
            .ok_or(ClientFault::Record)?;
        let bytes = ImageChunk::new(bytes).ok_or(ClientFault::Record)?;
        self.forget_stale();
        self.send(&Message::Chunk { offset, bytes })?;
        loop {
            match self.answer(Kind::Chunk)? {
                Answer::Taken { end: taken } if taken == end => return Ok(()),
                Answer::Taken { .. } => {}
                Answer::Welcome { .. }
                | Answer::Record { .. }
                | Answer::Action { .. }
                | Answer::Written { .. }
                | Answer::Refused { .. }
                | Answer::Kept
                | Answer::Forgotten
                | Answer::Opened
                | Answer::Updated
                | Answer::Shown
                | Answer::Turned { .. }
                | Answer::Tapped { .. }
                | Answer::Closed => return Err(ClientFault::Refused(Refusal::Unexpected)),
            }
        }
    }

    /// Shows a dial on the device in place of the view of the layer.
    ///
    /// # Errors
    ///
    /// Returns a fault when the device refuses the dial or gives no answer, as a device without dials does.
    pub fn show_dial(&mut self, dial: &Dial) -> Result<(), ClientFault> {
        let label = DialLabel::new(dial.label().as_str().as_bytes()).ok_or(ClientFault::Record)?;
        self.forget_stale();
        // The events of an earlier dial belong to no later one.
        self.dial_events.clear();
        self.send(&Message::Dial {
            lowest: dial.lowest(),
            highest: dial.highest(),
            value: dial.value(),
            label,
        })?;
        match self.answer(Kind::Dial)? {
            Answer::Shown => Ok(()),
            Answer::Welcome { .. }
            | Answer::Record { .. }
            | Answer::Action { .. }
            | Answer::Written { .. }
            | Answer::Refused { .. }
            | Answer::Kept
            | Answer::Forgotten
            | Answer::Opened
            | Answer::Taken { .. }
            | Answer::Updated
            | Answer::Turned { .. }
            | Answer::Tapped { .. }
            | Answer::Closed => Err(ClientFault::Refused(Refusal::Unexpected)),
        }
    }

    /// Sets the value of the dial that the device shows, which takes no answer.
    ///
    /// # Errors
    ///
    /// Returns a fault when the channel fails.
    pub fn set_dial(&mut self, value: i16) -> Result<(), ClientFault> {
        self.send(&Message::Set { value })
    }

    /// Closes the dial that the device shows, which takes no answer.
    ///
    /// # Errors
    ///
    /// Returns a fault when the channel fails.
    pub fn close_dial(&mut self) -> Result<(), ClientFault> {
        self.send(&Message::Close)
    }

    /// Waits up to `wait` for the next turn, tap, or close of the dial, and keeps the host actions that arrive before it.
    ///
    /// Every other answer belongs to an earlier request, so it drops.
    ///
    /// # Errors
    ///
    /// Returns a fault when the channel fails.
    pub fn next_dial_event(&mut self, wait: Duration) -> Result<Option<Answer>, ClientFault> {
        if let Some(event) = self.dial_events.pop_front() {
            return Ok(Some(event));
        }
        loop {
            match self.next_answer(wait)? {
                None => return Ok(None),
                Some(Answer::Action { id }) => self.actions.push_back(id),
                Some(event @ (Answer::Turned { .. } | Answer::Tapped { .. } | Answer::Closed)) => {
                    return Ok(Some(event));
                }
                Some(
                    Answer::Welcome { .. }
                    | Answer::Record { .. }
                    | Answer::Written { .. }
                    | Answer::Refused { .. }
                    | Answer::Kept
                    | Answer::Forgotten
                    | Answer::Opened
                    | Answer::Taken { .. }
                    | Answer::Updated
                    | Answer::Shown,
                ) => {}
            }
        }
    }

    /// Gives the device up to four gauges, each a label and a percentage, which take no answer.
    ///
    /// # Errors
    ///
    /// Returns a fault for gauges that no message holds and when the channel fails.
    pub fn send_gauges(&mut self, gauges: &[(&str, u8)]) -> Result<(), ClientFault> {
        let list: Option<Vec<Gauge<'_>>> = gauges
            .iter()
            .map(|(label, percent)| {
                Some(Gauge {
                    label: label.as_bytes(),
                    percent: Level::new(*percent)?,
                })
            })
            .collect();
        let mut out = [0; 1 + GAUGES_LIMIT * (2 + GAUGE_LABEL_LIMIT)];
        let gauges = list
            .and_then(|list| GaugeList::write(&list, &mut out))
            .ok_or(ClientFault::Record)?;
        self.send(&Message::Gauges { gauges })
    }

    /// Ends the image, after which the device starts it.
    ///
    /// # Errors
    ///
    /// Returns a fault when the device refuses the image or gives no answer.
    pub fn finish_update(&mut self) -> Result<(), ClientFault> {
        self.forget_stale();
        self.send(&Message::Finish)?;
        match self.answer(Kind::Finish)? {
            Answer::Updated => Ok(()),
            Answer::Welcome { .. }
            | Answer::Record { .. }
            | Answer::Action { .. }
            | Answer::Written { .. }
            | Answer::Refused { .. }
            | Answer::Kept
            | Answer::Forgotten
            | Answer::Opened
            | Answer::Taken { .. }
            | Answer::Shown
            | Answer::Turned { .. }
            | Answer::Tapped { .. }
            | Answer::Closed => Err(ClientFault::Refused(Refusal::Unexpected)),
        }
    }
}

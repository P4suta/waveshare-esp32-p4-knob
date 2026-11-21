//! The topics and payloads that announce the dial to Home Assistant through Message Queuing Telemetry Transport (MQTT) discovery and report its events.

/// The topic on which Home Assistant publishes its status when it starts and when it stops, under its default name.
pub const STATUS_TOPIC: &str = "homeassistant/status";
/// The availability payload of a connected knob.
pub const AVAILABLE: &str = "online";
/// The availability payload that the broker publishes when the connection of a knob ends.
pub const UNAVAILABLE: &str = "offline";
/// The most bytes of a topic of a node, which the discovery topic of the longest node fills.
pub const TOPIC_CAPACITY: usize = "homeassistant/device/".len() + NodeId::MOST + "/config".len();
/// The most bytes of the payload of an event, which the payload of a counterclockwise step fills.
pub const EVENT_CAPACITY: usize = r#"{"event_type":"counterclockwise"}"#.len();

/// The output has no room for the whole text of a topic or a payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room;

/// Why a text is no node identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeFault {
    Empty,
    /// The text holds more than [`NodeId::MOST`] bytes.
    Long,
    /// The byte at this index lies outside `[a-zA-Z0-9_-]`.
    Character {
        at: usize,
    },
}

/// The identifier of one knob in its topics.
///
/// Home Assistant takes one or more characters of `[a-zA-Z0-9_-]` as the identifier of a device in a discovery topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeId<'a>(&'a str);

impl<'a> NodeId<'a> {
    /// The most bytes of an identifier, a bound of the core that keeps each topic short.
    pub const MOST: usize = 32;

    /// Takes a text as a node identifier.
    ///
    /// # Errors
    ///
    /// Returns [`NodeFault::Empty`] or [`NodeFault::Long`] for a text of another length, and otherwise the first byte outside the topic characters.
    pub const fn new(text: &'a str) -> Result<Self, NodeFault> {
        let bytes = text.as_bytes();
        if bytes.is_empty() {
            return Err(NodeFault::Empty);
        }
        if bytes.len() > Self::MOST {
            return Err(NodeFault::Long);
        }
        let mut at = 0;
        while at < bytes.len() {
            let byte = bytes[at];
            if !(byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-') {
                return Err(NodeFault::Character { at });
            }
            at += 1;
        }
        Ok(Self(text))
    }

    #[must_use]
    pub const fn as_str(self) -> &'a str {
        self.0
    }

    /// Writes the device discovery topic under the default prefix `homeassistant` and returns its length.
    ///
    /// # Errors
    ///
    /// Returns [`Room`] when the output is shorter than the topic.
    pub fn discovery_topic(self, out: &mut [u8]) -> Result<usize, Room> {
        write(out, |topic| topic.texts(&self.discovery_parts()))
    }

    /// Writes the topic of the dial events and returns its length.
    ///
    /// # Errors
    ///
    /// Returns [`Room`] when the output is shorter than the topic.
    pub fn state_topic(self, out: &mut [u8]) -> Result<usize, Room> {
        write(out, |topic| topic.texts(&self.state_parts()))
    }

    /// Writes the availability topic of the knob and returns its length.
    ///
    /// # Errors
    ///
    /// Returns [`Room`] when the output is shorter than the topic.
    pub fn availability_topic(self, out: &mut [u8]) -> Result<usize, Room> {
        write(out, |topic| topic.texts(&self.availability_parts()))
    }

    const fn discovery_parts(self) -> [&'a str; 3] {
        ["homeassistant/device/", self.0, "/config"]
    }

    const fn state_parts(self) -> [&'a str; 3] {
        ["p4knob/", self.0, "/dial"]
    }

    const fn availability_parts(self) -> [&'a str; 3] {
        ["p4knob/", self.0, "/availability"]
    }
}

/// The knob as Home Assistant lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Device<'a> {
    pub node: NodeId<'a>,
    /// The name that Home Assistant shows for the knob.
    pub name: &'a str,
    /// The version of the firmware.
    pub firmware: &'a str,
}

impl Device<'_> {
    /// Writes the device discovery payload, which announces the event entity of the dial, and returns its length.
    ///
    /// # Errors
    ///
    /// Returns [`Room`] when the output is shorter than the payload.
    pub fn discovery_payload(&self, out: &mut [u8]) -> Result<usize, Room> {
        let node = self.node;
        write(out, |json| {
            json.text("{\"device\":{\"identifiers\":[")?;
            json.string(&[node.0])?;
            json.text("],\"name\":")?;
            json.string(&[self.name])?;
            json.text(",\"manufacturer\":\"Waveshare\",\"model\":\"ESP32-P4-Knob-Touch-AMOLED-1.75\",\"sw_version\":")?;
            json.string(&[self.firmware])?;
            json.text("},\"origin\":{\"name\":\"P4 knob firmware\"},\"availability_topic\":")?;
            json.string(&node.availability_parts())?;
            json.text(",\"components\":{\"dial\":{\"platform\":\"event\",\"name\":\"Dial\",\"unique_id\":")?;
            json.string(&[node.0, "_dial"])?;
            json.text(",\"state_topic\":")?;
            json.string(&node.state_parts())?;
            json.text(",\"event_types\":[")?;
            for (index, event) in EventType::ALL.into_iter().enumerate() {
                if index > 0 {
                    json.text(",")?;
                }
                json.string(&[event.event_type()])?;
            }
            json.text("]}}}")
        })
    }
}

/// What the dial reports: one detent in either direction, or a tap on the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventType {
    Clockwise,
    Counterclockwise,
    Tap,
}

impl EventType {
    pub const ALL: [Self; 3] = [Self::Clockwise, Self::Counterclockwise, Self::Tap];

    /// Writes the event payload and returns its length.
    ///
    /// # Errors
    ///
    /// Returns [`Room`] when the output is shorter than the payload.
    pub fn payload(self, out: &mut [u8]) -> Result<usize, Room> {
        write(out, |json| {
            json.text("{\"event_type\":")?;
            json.string(&[self.event_type()])?;
            json.text("}")
        })
    }

    const fn event_type(self) -> &'static str {
        match self {
            Self::Clockwise => "clockwise",
            Self::Counterclockwise => "counterclockwise",
            Self::Tap => "tap",
        }
    }
}

/// The status that Home Assistant publishes on [`STATUS_TOPIC`], where `Online` asks the knob to publish its discovery payload again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Online,
    Offline,
}

impl Status {
    /// Reads the default payloads of the status alone.
    #[must_use]
    pub const fn parse(payload: &[u8]) -> Option<Self> {
        match payload {
            b"online" => Some(Self::Online),
            b"offline" => Some(Self::Offline),
            _ => None,
        }
    }
}

/// The node of one knob in its topics and the name that Home Assistant shows, both from the address of its chip.
///
/// The last three bytes of the address set one knob apart from the others of a home, as the advertised name of a radio does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeName {
    /// `p4knob-` and six lowercase hexadecimal digits.
    id: [u8; Self::ID_BYTES],
    /// `P4 knob ` and the same six digits.
    device: [u8; Self::DEVICE_BYTES],
}

impl NodeName {
    const ID_BYTES: usize = 13;
    const DEVICE_BYTES: usize = 14;

    /// The node and the name of the knob whose chip holds this address.
    #[must_use]
    pub const fn of(chip: [u8; 6]) -> Self {
        let [.., fourth, fifth, sixth] = chip;
        // The last three bytes of the chip address give the six hex digits of both names.
        let digits = [
            hex(fourth >> 4),
            hex(fourth & 0x0F),
            hex(fifth >> 4),
            hex(fifth & 0x0F),
            hex(sixth >> 4),
            hex(sixth & 0x0F),
        ];
        let mut id = *b"p4knob-000000";
        let mut device = *b"P4 knob 000000";
        let (_, id_digits) = id.split_at_mut(7);
        id_digits.copy_from_slice(&digits);
        let (_, device_digits) = device.split_at_mut(8);
        device_digits.copy_from_slice(&digits);
        Self { id, device }
    }

    /// The node in the topics.
    #[must_use]
    pub fn id(&self) -> NodeId<'_> {
        NodeId(text(&self.id))
    }

    /// The name that Home Assistant shows for the knob.
    #[must_use]
    pub fn device(&self) -> &str {
        text(&self.device)
    }
}

/// The text of bytes that this module wrote as ASCII.
fn text(bytes: &[u8]) -> &str {
    core::str::from_utf8(bytes).unwrap_or_default()
}

/// What reached the broker session of the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEvent {
    /// The store holds a broker, at the start or after a host kept a new one.
    Kept,
    /// The store holds no broker after a host made it forget the one before.
    Forgotten,
    /// The Wi-Fi link came up.
    LinkUp,
    /// The Wi-Fi link went down.
    LinkDown,
    /// The client connected to the broker and subscribed to [`STATUS_TOPIC`].
    Connected,
    /// The connection ended, and the client connects again on its own.
    Disconnected,
    /// Home Assistant published `online` on [`STATUS_TOPIC`], so it started and wants the announcement.
    AssistantOnline,
}

/// What the runtime does for the session after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionAsk {
    /// Start a client for the kept broker, which connects again on its own until a stop.
    Start,
    /// Stop the client, after the knob says that it leaves when it can, and start one for the kept broker in its place.
    Restart,
    /// Say that the knob leaves when the client holds a connection, and stop the client.
    Stop,
    /// Publish the discovery payload and then the availability of the knob.
    Announce,
}

/// Where the client of the broker stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientPhase {
    /// The store holds no broker, so no client runs.
    Unset,
    /// The store holds a broker, and the link has stayed down since, so no client runs yet.
    Parked,
    /// A client runs and connects to the broker on its own.
    Connecting,
    /// The client holds a connection to the broker.
    Connected,
}

/// The broker session of the device: whether the link is up and where the client stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session {
    link: bool,
    phase: ClientPhase,
}

impl Session {
    /// The session at the start, which holds no broker and no link.
    pub const START: Self = Self {
        link: false,
        phase: ClientPhase::Unset,
    };

    #[must_use]
    pub const fn phase(self) -> ClientPhase {
        self.phase
    }

    /// Takes one event and returns the next session with what the runtime has to do.
    ///
    /// A kept broker starts a client once the link is up, and the client then runs through lost links and lost connections until a forget.
    /// A broker that a host keeps while a client runs restarts the client with the new record.
    /// Each connection and each `online` of Home Assistant under a connection asks for the announcement.
    /// A report that the phase no longer awaits changes nothing, so a late report of a stopped client moves no session.
    #[must_use]
    pub const fn take(self, event: SessionEvent) -> (Self, Option<SessionAsk>) {
        let Self { link, phase } = self;
        let (link, phase, ask) = match (phase, event) {
            (ClientPhase::Unset | ClientPhase::Parked, SessionEvent::Kept) => {
                if link {
                    (link, ClientPhase::Connecting, Some(SessionAsk::Start))
                } else {
                    (link, ClientPhase::Parked, None)
                }
            }
            (ClientPhase::Connecting | ClientPhase::Connected, SessionEvent::Kept) => {
                (link, ClientPhase::Connecting, Some(SessionAsk::Restart))
            }
            (ClientPhase::Unset | ClientPhase::Parked, SessionEvent::Forgotten) => {
                (link, ClientPhase::Unset, None)
            }
            (ClientPhase::Connecting | ClientPhase::Connected, SessionEvent::Forgotten) => {
                (link, ClientPhase::Unset, Some(SessionAsk::Stop))
            }
            (ClientPhase::Parked, SessionEvent::LinkUp) => {
                (true, ClientPhase::Connecting, Some(SessionAsk::Start))
            }
            (
                ClientPhase::Unset | ClientPhase::Connecting | ClientPhase::Connected,
                SessionEvent::LinkUp,
            ) => (true, phase, None),
            (_, SessionEvent::LinkDown) => (false, phase, None),
            (ClientPhase::Connecting | ClientPhase::Connected, SessionEvent::Connected)
            | (ClientPhase::Connected, SessionEvent::AssistantOnline) => {
                (link, ClientPhase::Connected, Some(SessionAsk::Announce))
            }
            (ClientPhase::Connected, SessionEvent::Disconnected) => {
                (link, ClientPhase::Connecting, None)
            }
            (
                ClientPhase::Unset | ClientPhase::Parked,
                SessionEvent::Connected
                | SessionEvent::Disconnected
                | SessionEvent::AssistantOnline,
            )
            | (
                ClientPhase::Connecting,
                SessionEvent::Disconnected | SessionEvent::AssistantOnline,
            ) => (link, phase, None),
        };
        (Self { link, phase }, ask)
    }
}

/// Writes text into an output and refuses once the output can't hold the whole text.
struct Writer<'o> {
    out: &'o mut [u8],
    at: usize,
}

impl Writer<'_> {
    fn bytes(&mut self, bytes: &[u8]) -> Result<(), Room> {
        let end = self.at.checked_add(bytes.len()).ok_or(Room)?;
        self.out
            .get_mut(self.at..end)
            .ok_or(Room)?
            .copy_from_slice(bytes);
        self.at = end;
        Ok(())
    }

    fn text(&mut self, text: &str) -> Result<(), Room> {
        self.bytes(text.as_bytes())
    }

    fn texts(&mut self, texts: &[&str]) -> Result<(), Room> {
        texts.iter().try_for_each(|text| self.text(text))
    }

    /// Writes the texts as one JSON string.
    ///
    /// Section 7 of RFC 8259 requires an escape for the quotation mark, the reverse solidus, and each control character from U+0000 through U+001F.
    fn string(&mut self, texts: &[&str]) -> Result<(), Room> {
        self.bytes(b"\"")?;
        for byte in texts.iter().flat_map(|text| text.bytes()) {
            match byte {
                b'"' => self.bytes(b"\\\"")?,
                b'\\' => self.bytes(b"\\\\")?,
                0x08 => self.bytes(b"\\b")?,
                b'\t' => self.bytes(b"\\t")?,
                b'\n' => self.bytes(b"\\n")?,
                0x0C => self.bytes(b"\\f")?,
                b'\r' => self.bytes(b"\\r")?,
                0x00..=0x1F => {
                    self.bytes(&[b'\\', b'u', b'0', b'0', hex(byte >> 4), hex(byte & 0x0F)])?
                }
                _ => self.bytes(&[byte])?,
            }
        }
        self.bytes(b"\"")
    }
}

/// The lowercase hexadecimal digit of a value from 0 through 15.
const fn hex(nibble: u8) -> u8 {
    if nibble < 10 {
        b'0' + nibble
    } else {
        b'a' + nibble - 10
    }
}

/// Writes the text that `fill` gives and returns its length.
fn write(
    out: &mut [u8],
    fill: impl FnOnce(&mut Writer<'_>) -> Result<(), Room>,
) -> Result<usize, Room> {
    let mut writer = Writer { out, at: 0 };
    fill(&mut writer)?;
    Ok(writer.at)
}

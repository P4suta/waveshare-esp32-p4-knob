//! The packets of Message Queuing Telemetry Transport (MQTT) version 3.1.1 that the relay of the assistant session sends and reads.
//!
//! The relay stands for the client of the framework between the simulated knob and a real broker, so it writes the packets that a client sends.
//! Section 2.2.3 of [the specification](http://docs.oasis-open.org/mqtt/mqtt/v3.1.1/os/mqtt-v3.1.1-os.html#_Toc398718023) encodes the remaining length in up to four bytes of seven bits each.

/// The protocol level of version 3.1.1.
const LEVEL: u8 = 4;
/// The connect flag of a user name.
const USER_FLAG: u8 = 0x80;
/// The connect flag of a password.
const PASSWORD_FLAG: u8 = 0x40;
/// The connect flag that retains the message of a connection that ends without a word.
const WILL_RETAIN_FLAG: u8 = 0x20;
/// The connect flag that sends the message of a connection that ends without a word at quality of service 1.
const WILL_ONCE_FLAG: u8 = 0x08;
/// The connect flag of a message for a connection that ends without a word.
const WILL_FLAG: u8 = 0x04;
/// The connect flag of a clean session.
const CLEAN_FLAG: u8 = 0x02;

/// The packet that ends a connection with a word, so the broker publishes no `offline` for it.
pub const DISCONNECT: [u8; 2] = [0xE0, 0x00];
/// The packet that keeps a quiet connection alive.
pub const PING: [u8; 2] = [0xC0, 0x00];

/// What a connect packet carries.
pub struct Connect<'a> {
    pub client: &'a str,
    /// The topic of the message that the broker publishes when the connection ends without a word.
    pub will_topic: &'a str,
    pub will_payload: &'a [u8],
    pub user: Option<&'a str>,
    pub password: Option<&'a str>,
    /// The longest quiet time of the connection, in seconds.
    pub keep_alive: u16,
}

/// Writes the remaining length of a packet.
#[must_use]
pub fn remaining_length(mut length: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    loop {
        let mut byte = u8::try_from(length % 128).unwrap_or(0);
        length /= 128;
        if length > 0 {
            byte |= 0x80;
        }
        bytes.push(byte);
        if length == 0 {
            return bytes;
        }
    }
}

/// A text with its length in two bytes, as the specification writes each string.
fn text(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend(u16::try_from(bytes.len()).unwrap_or(u16::MAX).to_be_bytes());
    out.extend(bytes);
}

/// Frames a body behind its first byte and its remaining length.
fn framed(first: u8, body: &[u8]) -> Vec<u8> {
    let mut packet = Vec::from([first]);
    packet.extend(remaining_length(body.len()));
    packet.extend(body);
    packet
}

/// Writes a connect packet with a clean session and a retained message for a connection that ends without a word, at quality of service 1.
#[must_use]
pub fn connect(connect: &Connect<'_>) -> Vec<u8> {
    let mut flags = CLEAN_FLAG | WILL_FLAG | WILL_ONCE_FLAG | WILL_RETAIN_FLAG;
    if connect.user.is_some() {
        flags |= USER_FLAG;
    }
    if connect.password.is_some() {
        flags |= PASSWORD_FLAG;
    }
    let mut body = Vec::new();
    text(&mut body, b"MQTT");
    body.push(LEVEL);
    body.push(flags);
    body.extend(connect.keep_alive.to_be_bytes());
    text(&mut body, connect.client.as_bytes());
    text(&mut body, connect.will_topic.as_bytes());
    text(&mut body, connect.will_payload);
    if let Some(user) = connect.user {
        text(&mut body, user.as_bytes());
    }
    if let Some(password) = connect.password {
        text(&mut body, password.as_bytes());
    }
    framed(0x10, &body)
}

/// Writes a publish packet, at quality of service 1 with the packet identifier or at 0 without one.
#[must_use]
pub fn publish(topic: &str, payload: &[u8], once: Option<u16>, retain: bool) -> Vec<u8> {
    let mut first = 0x30;
    if retain {
        first |= 0x01;
    }
    let mut body = Vec::new();
    text(&mut body, topic.as_bytes());
    if let Some(identifier) = once {
        first |= 0x02;
        body.extend(identifier.to_be_bytes());
    }
    body.extend(payload);
    framed(first, &body)
}

/// Writes a subscribe packet for one topic at quality of service 0.
#[must_use]
pub fn subscribe(identifier: u16, topic: &str) -> Vec<u8> {
    let mut body = Vec::from(identifier.to_be_bytes());
    text(&mut body, topic.as_bytes());
    body.push(0);
    framed(0x82, &body)
}

/// Writes the acknowledgement of a publish at quality of service 1.
#[must_use]
pub fn acknowledge(identifier: u16) -> Vec<u8> {
    framed(0x40, &identifier.to_be_bytes())
}

/// One packet that the broker sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packet {
    /// The answer to a connect with its return code, where zero accepts.
    ConnectAnswer { code: u8 },
    /// A message on a subscribed topic, with the identifier of a message at quality of service 1.
    Message {
        topic: String,
        payload: Vec<u8>,
        once: Option<u16>,
    },
    /// Any other packet, with its type.
    Other { kind: u8 },
}

/// Reads the first whole packet of the bytes and returns it with the bytes that it took, or none while the bytes hold no whole packet.
#[must_use]
pub fn next(bytes: &[u8]) -> Option<(Packet, usize)> {
    let first = *bytes.first()?;
    let mut length = 0_usize;
    let mut at = 1;
    let mut scale = 1_usize;
    loop {
        let byte = *bytes.get(at)?;
        length += usize::from(byte & 0x7F) * scale;
        scale *= 128;
        at += 1;
        if byte & 0x80 == 0 {
            break;
        }
        if at > 4 {
            return Some((Packet::Other { kind: first >> 4 }, bytes.len()));
        }
    }
    let body = bytes.get(at..at + length)?;
    let packet = match first >> 4 {
        2 => Packet::ConnectAnswer {
            code: body.get(1).copied().unwrap_or(u8::MAX),
        },
        3 => {
            let topic_length = usize::from(u16::from_be_bytes([
                body.first().copied().unwrap_or(0),
                body.get(1).copied().unwrap_or(0),
            ]));
            let topic = body.get(2..2 + topic_length).unwrap_or_default();
            let mut rest = 2 + topic_length;
            let once = if first & 0x06 == 0 {
                None
            } else {
                let identifier = u16::from_be_bytes([
                    body.get(rest).copied().unwrap_or(0),
                    body.get(rest + 1).copied().unwrap_or(0),
                ]);
                rest += 2;
                Some(identifier)
            };
            Packet::Message {
                topic: String::from_utf8_lossy(topic).into_owned(),
                payload: body.get(rest..).unwrap_or_default().to_vec(),
                once,
            }
        }
        kind => Packet::Other { kind },
    };
    Some((packet, at + length))
}

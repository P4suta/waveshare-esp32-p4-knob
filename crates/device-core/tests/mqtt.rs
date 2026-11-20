use device_core::mqtt::{
    AVAILABLE, Device, DialEvent, NodeFault, NodeId, Room, STATUS_TOPIC, Status, UNAVAILABLE,
};

const NODE: &str = "knob-01";

/// The discovery payload of the knob `knob-01` named `Desk knob` with the firmware `0.1.0`.
const PAYLOAD: &str = r#"{"device":{"identifiers":["knob-01"],"name":"Desk knob","manufacturer":"Waveshare","model":"ESP32-P4-Knob-Touch-AMOLED-1.75","sw_version":"0.1.0"},"origin":{"name":"P4 knob firmware"},"availability_topic":"p4knob/knob-01/availability","components":{"dial":{"platform":"event","name":"Dial","unique_id":"knob-01_dial","state_topic":"p4knob/knob-01/dial","event_types":["clockwise","counterclockwise","tap"]}}}"#;

fn node(text: &str) -> NodeId<'_> {
    NodeId::new(text)
        .unwrap_or_else(|fault| unreachable!("{text} is a valid identifier: {fault:?}"))
}

fn device<'a>(name: &'a str, firmware: &'a str) -> Device<'a> {
    Device {
        node: node(NODE),
        name,
        firmware,
    }
}

/// The discovery payload of `knob-01` around a name and a firmware version that the test already escaped.
fn payload(name: &str, firmware: &str) -> String {
    format!(
        r#"{{"device":{{"identifiers":["knob-01"],"name":"{name}","manufacturer":"Waveshare","model":"ESP32-P4-Knob-Touch-AMOLED-1.75","sw_version":"{firmware}"}},"origin":{{"name":"P4 knob firmware"}},"availability_topic":"p4knob/knob-01/availability","components":{{"dial":{{"platform":"event","name":"Dial","unique_id":"knob-01_dial","state_topic":"p4knob/knob-01/dial","event_types":["clockwise","counterclockwise","tap"]}}}}}}"#
    )
}

/// The text that a writer gives in an ample output.
fn written(write: impl Fn(&mut [u8]) -> Result<usize, Room>) -> Result<String, Room> {
    let mut out = [0; 1024];
    let length = write(&mut out)?;
    let text = out
        .get(..length)
        .unwrap_or_else(|| unreachable!("a writer returns a length within its output"));
    Ok(String::from_utf8(text.to_vec())
        .unwrap_or_else(|error| unreachable!("a writer gives UTF-8 text: {error}")))
}

/// Gives a writer every output shorter than the expected text and then one of its length.
fn assert_room(expected: &str, write: impl Fn(&mut [u8]) -> Result<usize, Room>) {
    for length in 0..expected.len() {
        let mut out = vec![0; length];
        assert_eq!(
            write(&mut out),
            Err(Room),
            "an output of {length} bytes for {expected}"
        );
    }
    let mut out = vec![0; expected.len()];
    assert_eq!(write(&mut out), Ok(expected.len()), "{expected}");
    assert_eq!(out, expected.as_bytes(), "{expected}");
}

/// The escape that a JSON string holds for a control character, written apart from the encoder.
fn escaped(control: u8) -> String {
    match control {
        0x08 => "\\b".to_owned(),
        0x09 => "\\t".to_owned(),
        0x0A => "\\n".to_owned(),
        0x0C => "\\f".to_owned(),
        0x0D => "\\r".to_owned(),
        _ => format!("\\u{control:04x}"),
    }
}

#[test]
fn a_node_identifier_takes_the_topic_characters_of_home_assistant() {
    let longest = "a".repeat(NodeId::MOST);
    for text in [
        "a",
        "Z",
        "7",
        "_",
        "-",
        "Knob-01_desk",
        "0123456789",
        longest.as_str(),
    ] {
        assert_eq!(NodeId::new(text).map(NodeId::as_str), Ok(text), "{text}");
    }
}

#[test]
fn a_node_identifier_refuses_each_text_outside_the_topic_rule() {
    assert_eq!(NodeId::new(""), Err(NodeFault::Empty));
    let longer = "a".repeat(NodeId::MOST + 1);
    assert_eq!(NodeId::new(&longer), Err(NodeFault::Long));
    for (text, at) in [
        ("knob/01", 4),
        ("knob+", 4),
        ("knob#", 4),
        ("knob 01", 4),
        ("knob.01", 4),
        ("knob\"", 4),
        ("knob\n", 4),
        ("kn\u{f6}b", 2),
    ] {
        assert_eq!(
            NodeId::new(text),
            Err(NodeFault::Character { at }),
            "{text:?}"
        );
    }
}

#[test]
fn the_topics_put_the_node_between_their_fixed_levels() {
    let knob = node(NODE);
    assert_eq!(
        written(|out| knob.discovery_topic(out)).as_deref(),
        Ok("homeassistant/device/knob-01/config")
    );
    assert_eq!(
        written(|out| knob.state_topic(out)).as_deref(),
        Ok("p4knob/knob-01/dial")
    );
    assert_eq!(
        written(|out| knob.availability_topic(out)).as_deref(),
        Ok("p4knob/knob-01/availability")
    );
    assert_eq!(STATUS_TOPIC, "homeassistant/status");
    assert_eq!(
        (AVAILABLE, UNAVAILABLE),
        ("online", "offline"),
        "the defaults of an availability topic"
    );
}

#[test]
fn the_discovery_payload_announces_one_event_entity_with_every_dial_event() {
    assert_eq!(
        written(|out| device("Desk knob", "0.1.0").discovery_payload(out)).as_deref(),
        Ok(PAYLOAD)
    );
    assert_eq!(
        payload("Desk knob", "0.1.0"),
        PAYLOAD,
        "the template of the escape tests"
    );
}

#[test]
fn the_discovery_payload_escapes_what_a_json_string_has_to_escape() {
    assert_eq!(
        written(|out| device("Desk \"knob\" \\ /", "0.1.0\t").discovery_payload(out)),
        Ok(payload("Desk \\\"knob\\\" \\\\ /", "0.1.0\\t"))
    );
    for control in 0x00..=0x1F_u8 {
        let name = format!("a{}b", char::from(control));
        let expected = format!("a{}b", escaped(control));
        assert_eq!(
            written(|out| device(&name, "0.1.0").discovery_payload(out)),
            Ok(payload(&expected, "0.1.0")),
            "U+{control:04X}"
        );
    }
    let kept = "space \u{7f} \u{e9}\u{20ac}\u{1d11e}";
    assert_eq!(
        written(|out| device(kept, kept).discovery_payload(out)),
        Ok(payload(kept, kept)),
        "a space, U+007F, and characters of two, three, and four bytes stay unchanged"
    );
}

#[test]
fn each_event_payload_names_its_event_type() {
    let payloads = DialEvent::ALL.map(|event| written(|out| event.payload(out)));
    assert_eq!(
        payloads,
        [
            Ok(r#"{"event_type":"clockwise"}"#.to_owned()),
            Ok(r#"{"event_type":"counterclockwise"}"#.to_owned()),
            Ok(r#"{"event_type":"tap"}"#.to_owned()),
        ]
    );
}

#[test]
fn each_writer_takes_room_for_its_whole_text_or_refuses() {
    let knob = node(NODE);
    assert_room("homeassistant/device/knob-01/config", |out| {
        knob.discovery_topic(out)
    });
    assert_room("p4knob/knob-01/dial", |out| knob.state_topic(out));
    assert_room("p4knob/knob-01/availability", |out| {
        knob.availability_topic(out)
    });
    assert_room(&payload("\\\"\\u0000\\n", "\\\\"), |out| {
        device("\"\u{0}\n", "\\").discovery_payload(out)
    });
    assert_room(r#"{"event_type":"counterclockwise"}"#, |out| {
        DialEvent::Counterclockwise.payload(out)
    });
}

#[test]
fn the_status_of_home_assistant_reads_its_two_payloads_alone() {
    assert_eq!(Status::parse(b"online"), Some(Status::Online));
    assert_eq!(Status::parse(b"offline"), Some(Status::Offline));
    for payload in [
        &b""[..],
        b"Online",
        b"ONLINE",
        b" online",
        b"online ",
        b"online\n",
        b"onlin",
        b"onlinee",
        b"offline\0",
        b"\xff",
        b"1",
    ] {
        assert_eq!(Status::parse(payload), None, "{}", payload.escape_ascii());
    }
}

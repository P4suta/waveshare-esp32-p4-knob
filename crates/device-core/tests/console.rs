use device_core::{
    console::{Command, CommandFault, LineBuffer, LineFault, Reply},
    diagnostics::{LinkCounters, TimeSync, WifiReading},
    wifi::{Credentials, Lengths, Passphrase, PassphraseFault, Ssid, SsidFault, Station},
};

/// The join of a protected network, or none for a fixture that the core refuses.
fn protected(name: &str, passphrase: &str) -> Option<Command> {
    Some(Command::WifiJoin(Credentials::protected(
        Ssid::new(name.as_bytes()).ok()?,
        Passphrase::new(passphrase.as_bytes()).ok()?,
    )))
}

/// The join of an open network, or none for a fixture that the core refuses.
fn open(name: &str) -> Option<Command> {
    Some(Command::WifiJoin(Credentials::open(
        Ssid::new(name.as_bytes()).ok()?,
    )))
}

/// Checks that a line parses as the join of a fixture that the core accepts.
fn parses_as(line: &str, join: Option<Command>, note: &str) {
    assert!(join.is_some(), "the fixture of {note} is valid");
    assert_eq!(Command::parse(line).ok(), join, "{note}");
}

#[test]
fn every_plain_command_has_one_spelling() {
    for (line, command) in [
        ("", Command::Empty),
        ("   ", Command::Empty),
        ("help", Command::Help),
        ("info", Command::Info),
        ("wifi status", Command::WifiStatus),
        ("wifi forget", Command::WifiForget),
        ("  wifi status  ", Command::WifiStatus),
    ] {
        assert_eq!(Command::parse(line), Ok(command), "{line:?}");
    }
    for line in [
        "Help",
        "wifi",
        "wifi statuses",
        "restart",
        "wifi forget now",
    ] {
        assert_eq!(Command::parse(line), Err(CommandFault::Unknown), "{line:?}");
    }
}

#[test]
fn a_join_takes_the_name_and_the_passphrase_that_a_tab_separates() {
    parses_as(
        "wifi join home net\tcorrect horse battery",
        protected("home net", "correct horse battery"),
        "a protected network",
    );
    parses_as(
        "wifi join cafe",
        open("cafe"),
        "a join without a tab, which names an open network",
    );
    parses_as(
        "wifi join home\t  spaced out ",
        protected("home", "  spaced out "),
        "a passphrase that keeps its spaces",
    );
}

#[test]
fn a_join_refuses_a_name_or_a_passphrase_that_the_core_refuses() {
    assert_eq!(
        Command::parse("wifi join \tsecret-passphrase"),
        Err(CommandFault::Name(SsidFault::Empty))
    );
    assert_eq!(
        Command::parse("wifi join abcdefghijklmnopqrstuvwxyz0123456"),
        Err(CommandFault::Name(SsidFault::Long))
    );
    assert_eq!(
        Command::parse("wifi join home\tshort"),
        Err(CommandFault::Passphrase(PassphraseFault::Short))
    );
    assert_eq!(
        Command::parse("wifi join home\t"),
        Err(CommandFault::Passphrase(PassphraseFault::Short)),
        "a tab without a passphrase names no open network"
    );
}

#[test]
fn no_debug_form_and_no_reply_shows_a_byte_of_a_passphrase() {
    let line = "wifi join home\tcorrect horse battery";
    let command = Command::parse(line);
    assert!(
        !format!("{command:?}").contains("correct horse"),
        "{command:?}"
    );
    if let Ok(Command::WifiJoin(credentials)) = command {
        let kept = Reply::Kept(credentials.lengths()).to_string();
        assert!(!kept.contains("correct"), "{kept}");
        assert!(!kept.contains("home"), "{kept}");
    }
}

#[test]
fn each_reply_names_its_outcome_on_one_line() {
    for (reply, text) in [
        (
            Reply::Kept(Lengths {
                ssid: 4,
                passphrase: Some(21),
            }),
            "console wifi kept name=4 passphrase=21",
        ),
        (
            Reply::Kept(Lengths {
                ssid: 4,
                passphrase: None,
            }),
            "console wifi kept name=4 passphrase=open",
        ),
        (Reply::Forgotten, "console wifi forgot"),
        (Reply::StoreRefused, "console wifi store refused"),
        (
            Reply::Status(WifiReading {
                station: Station::Waiting { failures: 3 },
                time: TimeSync::Failed,
            }),
            "console wifi state=waiting failures=3 time=failed",
        ),
        (
            Reply::Status(WifiReading::START),
            "console wifi state=unset failures=0 time=unsynced",
        ),
        (
            Reply::Info {
                version: "0.1.0",
                slot: 2,
                link: LinkCounters {
                    frames: 12,
                    refused: 1,
                    departures: 3,
                },
                wifi: WifiReading {
                    station: Station::Up { failures: 2 },
                    time: TimeSync::Synced,
                },
            },
            "console info version=0.1.0 slot=2 frames=12 refused=1 departures=3 wifi=up time=synced",
        ),
        (
            Reply::Refused(CommandFault::Unknown),
            "console unknown command, and help lists the commands",
        ),
        (
            Reply::Refused(CommandFault::Name(SsidFault::Zero)),
            "console wifi refused the name: zero octet",
        ),
        (
            Reply::Refused(CommandFault::Passphrase(PassphraseFault::Character)),
            "console wifi refused the passphrase: character outside 32 to 126",
        ),
        (
            Reply::Dropped(LineFault::TooLong),
            "console line dropped: too long",
        ),
        (
            Reply::Help,
            "console commands: help, info, wifi join NAME<TAB>PASSPHRASE, wifi join NAME, wifi forget, wifi status",
        ),
    ] {
        let shown = reply.to_string();
        assert_eq!(shown, text);
        assert!(!shown.contains('\n'), "{shown}");
    }
}

#[test]
fn a_fed_line_reaches_its_handler_and_leaves_no_byte_behind() {
    let mut buffer = LineBuffer::new();
    let mut handled = Vec::new();
    for &byte in b"wifi join home\tcorrect horse battery\ninfo\n" {
        if let Some(length) = buffer.feed(byte, |line| line.map(str::len)) {
            handled.push(length);
            assert!(buffer.is_blank(), "a handled line leaves no typed byte");
        }
    }
    assert_eq!(handled, [Ok(36), Ok(4)]);
}

#[test]
fn a_wiped_buffer_holds_no_byte_of_its_last_line() {
    let mut buffer = LineBuffer::new();
    let mut completed = None;
    for &byte in b"wifi join home\tcorrect horse battery\n" {
        if let Some(line) = buffer.push(byte) {
            completed = Some(line.map(str::len));
        }
    }
    assert_eq!(completed, Some(Ok(36)));
    assert!(!buffer.is_blank(), "a completed line stays in the buffer");
    buffer.wipe();
    assert!(buffer.is_blank(), "the wipe leaves no typed byte");
}

use xtask::registry::{Board, Coverage, RegistryFault, Sources, check};

const PORTS: &str = "\
/// Delivers knob samples.
pub trait KnobIo {
    fn next(&mut self) -> impl Future<Output = KnobSample>;
}

pub trait HidIo {
    fn changed(&mut self) -> impl Future<Output = bool>;
}

trait Private {}
";

const FAKES: &str = "\
pub struct FakeKnob {
    samples: Receiver<KnobSample>,
}

impl KnobIo for FakeKnob {
    fn next(&mut self) -> impl Future<Output = KnobSample> {}
}

pub struct FakeHid<'a> {
    sent: &'a Sender<Report>,
}

impl<'a> HidIo for FakeHid<'a> {
    fn changed(&mut self) -> impl Future<Output = bool> {}
}

pub struct Orphan;

impl Default for FakeKnob {
    fn default() -> Self {}
}
";

const CASES: &str = "\
#[test]
fn a_detent_sends_one_stroke() {}

#[test]
fn a_lost_link_sends_nothing() -> io::Result<()> {
    Ok(())
}

fn helper() {}
";

const SOURCES: Sources<'static> = Sources {
    ports: PORTS,
    fakes: FAKES,
    cases: CASES,
};

const BOARD: Board<'static> = Board {
    bus_devices: &["power", "clock"],
    wires: &[
        "knob clockwise",
        "knob counterclockwise",
        "clock interrupt",
        "bus data",
    ],
};

const REGISTRY: &str = r#"
[[deferral]]
name = "simulator"
reason = "The simulator issue adds the host input of each peripheral."

[[deferral]]
name = "desk tools"
reason = "The desk tools issue adds the remaining bus devices and the diagnostics pages."

[[peripheral]]
name = "knob"
wires = ["knob clockwise", "knob counterclockwise"]
port = "KnobIo"
fake = "FakeKnob"
cases = ["a_detent_sends_one_stroke"]
simulator = { deferred = "simulator" }
diagnostics = { deferred = "desk tools" }
settings = { none = "The layer of a profile holds the knob's feel." }

[[peripheral]]
name = "host link"
port = "HidIo"
fake = "FakeHid"
cases = ["a_detent_sends_one_stroke", "a_lost_link_sends_nothing"]
simulator = { deferred = "simulator" }
diagnostics = { deferred = "desk tools" }
settings = { none = "The link has no setting." }

[[peripheral]]
name = "power"
bus_device = "power"
deferred = "desk tools"

[[peripheral]]
name = "clock"
bus_device = "clock"
deferred = "desk tools"
wires = ["clock interrupt"]

[[peripheral]]
name = "shared bus"
wires = ["bus data"]
adapter = "Each bus device port shares the bus inside the firmware adapters."
"#;

fn with(from: &str, to: &str) -> String {
    assert!(REGISTRY.contains(from), "{from}");
    REGISTRY.replacen(from, to, 1)
}

fn checked(registry: &str) -> Result<Coverage, RegistryFault> {
    check(registry, &SOURCES, &BOARD)
}

fn text(value: &str) -> String {
    value.to_owned()
}

#[test]
fn a_registry_that_matches_its_sources_passes() {
    assert_eq!(
        checked(REGISTRY),
        Ok(Coverage {
            implemented: 2,
            deferred: 2,
            adapters: 1,
            cases: 2,
        })
    );
}

#[test]
fn a_record_of_the_adapters_alone_states_its_reason() {
    let reason = "adapter = \"Each bus device port shares the bus inside the firmware adapters.\"";
    assert_eq!(
        checked(&with(reason, "adapter = \"\"")),
        Err(RegistryFault::MissingField {
            peripheral: text("shared bus"),
            field: "port",
        })
    );
    assert_eq!(
        checked(&with(reason, "adapter = true")),
        Err(RegistryFault::MissingField {
            peripheral: text("shared bus"),
            field: "port",
        })
    );
    assert_eq!(
        checked(&with(&format!("{reason}\n"), "")),
        Err(RegistryFault::MissingField {
            peripheral: text("shared bus"),
            field: "port",
        })
    );
}

#[test]
fn a_registry_has_to_parse_and_hold_a_peripheral() {
    assert!(matches!(
        checked("[[peripheral"),
        Err(RegistryFault::Syntax(_))
    ));
    assert_eq!(checked(""), Err(RegistryFault::NoPeripheral));
    assert_eq!(
        checked("[[deferral]]\nname = \"simulator\"\nreason = \"later\"\n"),
        Err(RegistryFault::NoPeripheral)
    );
}

#[test]
fn each_field_of_a_record_is_required_while_the_others_hold() {
    for (line, field) in [
        ("port = \"KnobIo\"\n", "port"),
        ("fake = \"FakeKnob\"\n", "fake"),
        ("cases = [\"a_detent_sends_one_stroke\"]\n", "cases"),
        (
            "simulator = { deferred = \"simulator\" }\ndiagnostics = { deferred = \"desk tools\" }\nsettings = { none = \"The layer",
            "simulator",
        ),
    ] {
        let registry = if field == "simulator" {
            with(
                "simulator = { deferred = \"simulator\" }\ndiagnostics",
                "diagnostics",
            )
        } else {
            with(line, "")
        };
        assert_eq!(
            checked(&registry),
            Err(RegistryFault::MissingField {
                peripheral: text("knob"),
                field,
            }),
            "{field}"
        );
    }
    assert_eq!(
        checked(&with("name = \"knob\"\n", "")),
        Err(RegistryFault::MissingField {
            peripheral: text("record 1"),
            field: "name",
        })
    );
    assert_eq!(
        checked(&with("name = \"simulator\"\n", "")),
        Err(RegistryFault::MissingField {
            peripheral: text("deferral 1"),
            field: "name",
        })
    );
    assert_eq!(
        checked(&with(
            "reason = \"The simulator issue adds the host input of each peripheral.\"\n",
            ""
        )),
        Err(RegistryFault::MissingField {
            peripheral: text("simulator"),
            field: "reason",
        })
    );
    assert_eq!(
        checked(&with(
            "deferred = \"desk tools\"\n\n[[peripheral]]\nname = \"clock\"",
            "\n[[peripheral]]\nname = \"clock\""
        )),
        Err(RegistryFault::MissingField {
            peripheral: text("power"),
            field: "port",
        })
    );
}

#[test]
fn a_peripheral_name_appears_once() {
    assert_eq!(
        checked(&with("name = \"host link\"", "name = \"knob\"")),
        Err(RegistryFault::RepeatedPeripheral(text("knob")))
    );
}

#[test]
fn deferred_work_is_listed_and_every_listed_entry_is_used() {
    assert_eq!(
        checked(&with(
            "simulator = { deferred = \"simulator\" }\ndiagnostics = { deferred = \"desk tools\" }\nsettings = { none = \"The layer",
            "simulator = { deferred = \"host preview\" }\ndiagnostics = { deferred = \"desk tools\" }\nsettings = { none = \"The layer"
        )),
        Err(RegistryFault::UnknownDeferral {
            peripheral: text("knob"),
            deferral: text("host preview"),
        })
    );
    assert_eq!(
        checked(&with(
            "bus_device = \"power\"\ndeferred = \"desk tools\"",
            "bus_device = \"power\"\ndeferred = \"later\""
        )),
        Err(RegistryFault::UnknownDeferral {
            peripheral: text("power"),
            deferral: text("later"),
        })
    );
    let unused = format!(
        "{REGISTRY}\n[[deferral]]\nname = \"presets\"\nreason = \"The preset issue adds the settings pages.\"\n"
    );
    assert_eq!(
        checked(&unused),
        Err(RegistryFault::UnusedDeferral(text("presets")))
    );
}

#[test]
fn a_facet_states_deferred_work_or_a_reason() {
    for (from, to) in [
        (
            "settings = { none = \"The link has no setting.\" }",
            "settings = { none = \"\" }",
        ),
        (
            "settings = { none = \"The link has no setting.\" }",
            "settings = \"none\"",
        ),
        (
            "settings = { none = \"The link has no setting.\" }",
            "settings = { page = \"link\" }",
        ),
        (
            "settings = { none = \"The link has no setting.\" }",
            "settings = { none = \"The link has no setting.\", deferred = \"simulator\" }",
        ),
    ] {
        assert_eq!(
            checked(&with(from, to)),
            Err(RegistryFault::Facet {
                peripheral: text("host link"),
                facet: "settings",
            }),
            "{to}"
        );
    }
}

#[test]
fn a_record_names_items_that_exist() {
    assert_eq!(
        checked(&with("port = \"KnobIo\"", "port = \"DialIo\"")),
        Err(RegistryFault::UnknownPort {
            peripheral: text("knob"),
            port: text("DialIo"),
        })
    );
    assert_eq!(
        checked(&with("port = \"KnobIo\"", "port = \"Private\"")),
        Err(RegistryFault::UnknownPort {
            peripheral: text("knob"),
            port: text("Private"),
        })
    );
    assert_eq!(
        checked(&with("fake = \"FakeKnob\"", "fake = \"FakeDial\"")),
        Err(RegistryFault::UnknownFake {
            peripheral: text("knob"),
            fake: text("FakeDial"),
        })
    );
    assert_eq!(
        checked(&with("fake = \"FakeKnob\"", "fake = \"Orphan\"")),
        Err(RegistryFault::FakeWithoutPort {
            fake: text("Orphan"),
            port: text("KnobIo"),
        })
    );
    assert_eq!(
        checked(&with("fake = \"FakeKnob\"", "fake = \"FakeHid\"")),
        Err(RegistryFault::FakeWithoutPort {
            fake: text("FakeHid"),
            port: text("KnobIo"),
        })
    );
    assert_eq!(
        checked(&with(
            "cases = [\"a_detent_sends_one_stroke\"]",
            "cases = [\"a_detent_sends_two_strokes\"]"
        )),
        Err(RegistryFault::UnknownCase {
            peripheral: text("knob"),
            case: text("a_detent_sends_two_strokes"),
        })
    );
    assert_eq!(
        checked(&with(
            "cases = [\"a_detent_sends_one_stroke\"]",
            "cases = [\"helper\"]"
        )),
        Err(RegistryFault::UnknownCase {
            peripheral: text("knob"),
            case: text("helper"),
        })
    );
    assert_eq!(
        checked(&with(
            "cases = [\"a_detent_sends_one_stroke\"]",
            "cases = []"
        )),
        Err(RegistryFault::NoCase(text("knob")))
    );
}

#[test]
fn every_port_and_every_case_has_a_record() {
    let ports = format!("{PORTS}\npub trait KeysIo {{}}\n");
    assert_eq!(
        check(
            REGISTRY,
            &Sources {
                ports: &ports,
                ..SOURCES
            },
            &BOARD
        ),
        Err(RegistryFault::UnlistedPort(text("KeysIo")))
    );
    let fakes = format!("{FAKES}\npub struct Spare;\n\nimpl KnobIo for Spare {{}}\n");
    assert_eq!(
        check(
            REGISTRY,
            &Sources {
                fakes: &fakes,
                ..SOURCES
            },
            &BOARD
        ),
        Err(RegistryFault::UnlistedFake(text("Spare")))
    );
    let cases = format!("{CASES}\n#[test]\nfn a_key_changes_the_layer() {{}}\n");
    assert_eq!(
        check(
            REGISTRY,
            &Sources {
                cases: &cases,
                ..SOURCES
            },
            &BOARD
        ),
        Err(RegistryFault::UnlistedCase(text("a_key_changes_the_layer")))
    );
    let attributed =
        format!("{CASES}\n#[test]\n#[should_panic]\nfn a_stalled_task_stops_the_bench() {{}}\n");
    assert_eq!(
        check(
            REGISTRY,
            &Sources {
                cases: &attributed,
                ..SOURCES
            },
            &BOARD
        ),
        Err(RegistryFault::UnlistedCase(text(
            "a_stalled_task_stops_the_bench"
        )))
    );
}

#[test]
fn every_bus_device_of_the_board_has_a_record() {
    assert_eq!(
        check(
            REGISTRY,
            &SOURCES,
            &Board {
                bus_devices: &["power", "clock", "motion sensor"],
                ..BOARD
            }
        ),
        Err(RegistryFault::UnlistedBusDevice(text("motion sensor")))
    );
    assert_eq!(
        check(
            REGISTRY,
            &SOURCES,
            &Board {
                bus_devices: &["power"],
                ..BOARD
            }
        ),
        Err(RegistryFault::UnknownBusDevice {
            peripheral: text("clock"),
            device: text("clock"),
        })
    );
    assert_eq!(
        checked(&with("bus_device = \"clock\"", "bus_device = \"power\"")),
        Err(RegistryFault::UnlistedBusDevice(text("clock")))
    );
}

#[test]
fn every_wire_of_the_board_belongs_to_one_record() {
    assert_eq!(
        check(
            REGISTRY,
            &SOURCES,
            &Board {
                wires: &[
                    "knob clockwise",
                    "knob counterclockwise",
                    "clock interrupt",
                    "bus data",
                    "boot key"
                ],
                ..BOARD
            }
        ),
        Err(RegistryFault::UnlistedWire(text("boot key")))
    );
    assert_eq!(
        checked(&with(
            "wires = [\"clock interrupt\"]",
            "wires = [\"clock interrupt\", \"clock output\"]"
        )),
        Err(RegistryFault::UnknownWire {
            peripheral: text("clock"),
            wire: text("clock output"),
        })
    );
    assert_eq!(
        checked(&with(
            "wires = [\"clock interrupt\"]",
            "wires = [\"clock interrupt\", \"knob clockwise\"]"
        )),
        Err(RegistryFault::RepeatedWire(text("knob clockwise")))
    );
    assert_eq!(
        checked(&with("wires = [\"clock interrupt\"]\n", "")),
        Err(RegistryFault::UnlistedWire(text("clock interrupt")))
    );
    assert_eq!(
        checked(&with("wires = [\"clock interrupt\"]", "wires = [7]")),
        Err(RegistryFault::UnknownWire {
            peripheral: text("clock"),
            wire: text(""),
        })
    );
}

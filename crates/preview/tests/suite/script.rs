use device_core::{input::contact::Point, power::Charge};
use device_preview::{
    board::{Key, Part, Turn},
    script::{
        COMMANDS, DialStep, LINES, LONGEST_SWIPE_MS, LONGEST_WAIT_MS, Label, MOST_DETENTS,
        MOST_LOST, PowerInput, Reason, SHORTEST_SWIPE_MS, ScriptFault, Step, parse,
    },
};

const fn point(x: u16, y: u16) -> Point {
    Point { x, y }
}

#[test]
fn a_script_names_each_step_in_order() {
    let text = "# The host takes reports.\n\
                link up\n\
                \n\
                wait 600\n\
                turn cw\n\
                turn ccw 3\n\
                press boot\n\
                press power\n\
                touch 10 20\n\
                lift\n\
                tap 233 233\n\
                swipe 100 233 366 233 150\n\
                battery 64 charging\n\
                battery 100 charged\n\
                battery 30 discharging\n\
                battery 0 idle\n\
                battery absent\n\
                tilt\n\
                fail usb\n\
                fail guard\n\
                fail store\n\
                fail stream\n\
                lose 3\n\
                radio up\n\
                radio down\n\
                network down\n\
                network up\n\
                link down\n";
    assert_eq!(
        parse(text).as_deref(),
        Ok([
            Step::Link { up: true },
            Step::Wait { ms: 600 },
            Step::Turn {
                turn: Turn::Clockwise,
                detents: 1
            },
            Step::Turn {
                turn: Turn::Counterclockwise,
                detents: 3
            },
            Step::Press(Key::Boot),
            Step::Press(Key::Power),
            Step::Touch(point(10, 20)),
            Step::Lift,
            Step::Tap(point(233, 233)),
            Step::Swipe {
                from: point(100, 233),
                to: point(366, 233),
                ms: 150
            },
            Step::Battery(PowerInput::Connected {
                percent: 64,
                charge: Charge::Charging
            }),
            Step::Battery(PowerInput::Connected {
                percent: 100,
                charge: Charge::Charged
            }),
            Step::Battery(PowerInput::Connected {
                percent: 30,
                charge: Charge::Discharging
            }),
            Step::Battery(PowerInput::Connected {
                percent: 0,
                charge: Charge::Idle
            }),
            Step::Battery(PowerInput::Absent),
            Step::Tilt,
            Step::Fail(Part::Usb),
            Step::Fail(Part::Guard),
            Step::Fail(Part::Store),
            Step::Fail(Part::Stream),
            Step::Lose { samples: 3 },
            Step::Radio { up: true },
            Step::Radio { up: false },
            Step::Network { up: false },
            Step::Network { up: true },
            Step::Link { up: false },
        ]
        .as_slice())
    );
}

fn label(text: &str) -> Label {
    Label::new(text).unwrap_or_else(|| unreachable!("the test labels fit a line"))
}

#[test]
fn host_dial_and_gauges_lines_name_what_a_program_on_the_host_does() {
    let text = "host up\n\
                dial show -20 40 21 Room   temp\n\
                dial set -3\n\
                dial close\n\
                gauges CPU 37 Memory 70\n\
                host down\n";
    let Ok(steps) = parse(text) else {
        unreachable!("the script is valid: {:?}", parse(text));
    };
    assert_eq!(steps.len(), 6);
    assert_eq!(steps[0], Step::Host { up: true });
    assert_eq!(
        steps[1],
        Step::Dial(DialStep::Show {
            lowest: -20,
            highest: 40,
            value: 21,
            label: label("Room temp")
        }),
        "the rest of the line names the label with one space between its words"
    );
    assert_eq!(steps[2], Step::Dial(DialStep::Set { value: -3 }));
    assert_eq!(steps[3], Step::Dial(DialStep::Close));
    let Step::Gauges(line) = steps[4] else {
        unreachable!("the fifth line gives gauges");
    };
    assert_eq!(line.gauges(), [(label("CPU"), 37), (label("Memory"), 70)]);
    assert_eq!(steps[5], Step::Host { up: false });
}

#[test]
fn a_faulty_host_dial_or_gauges_line_fails_with_its_reason() {
    let cases = [
        ("host\n", Reason::Missing),
        ("host sideways\n", Reason::Malformed),
        ("host up now\n", Reason::Surplus),
        ("dial\n", Reason::Missing),
        ("dial spin\n", Reason::Malformed),
        ("dial show 0 100\n", Reason::Missing),
        ("dial show 0 100 5\n", Reason::Missing),
        ("dial show 0 100 x Lamp\n", Reason::Malformed),
        ("dial show 0 100 --5 Lamp\n", Reason::Malformed),
        ("dial show 0 40000 5 Lamp\n", Reason::Range),
        ("dial show -40000 0 5 Lamp\n", Reason::Range),
        ("dial show 0 100 5 Thirteen char\n", Reason::Range),
        ("dial set\n", Reason::Missing),
        ("dial set 1 2\n", Reason::Surplus),
        ("dial close now\n", Reason::Surplus),
        ("gauges\n", Reason::Missing),
        ("gauges CPU\n", Reason::Missing),
        ("gauges CPU x\n", Reason::Malformed),
        ("gauges CPU 101\n", Reason::Range),
        ("gauges Ninechars 5\n", Reason::Range),
        ("gauges A 1 B 2 C 3 D 4 E 5\n", Reason::Surplus),
    ];
    for (text, reason) in cases {
        assert_eq!(
            parse(text),
            Err(ScriptFault { line: 1, reason }),
            "{text:?}"
        );
    }
    for (accepted, rejected) in [
        ("dial set 32767", "dial set 32768"),
        ("dial set -32768", "dial set -32769"),
        ("gauges CPU 100", "gauges CPU 101"),
        ("gauges Eightchr 0", "gauges Ninechars 0"),
    ] {
        assert_eq!(
            parse(accepted).map(|steps| steps.len()),
            Ok(1),
            "{accepted}"
        );
        assert_eq!(
            parse(rejected),
            Err(ScriptFault {
                line: 1,
                reason: Reason::Range
            }),
            "{rejected}"
        );
    }
}

#[test]
fn spaces_around_the_words_of_a_line_change_nothing() {
    assert_eq!(
        parse("  turn   ccw  2  \n\t# indented comment\n   \n").as_deref(),
        Ok([Step::Turn {
            turn: Turn::Counterclockwise,
            detents: 2
        }]
        .as_slice())
    );
}

#[test]
fn the_command_list_holds_the_first_word_of_every_command_and_no_other() {
    let lines = [
        "wait 1",
        "turn cw",
        "press boot",
        "link up",
        "touch 0 0",
        "lift",
        "tap 0 0",
        "swipe 0 0 1 1 10",
        "battery absent",
        "tilt",
        "voice 0 0",
        "fail usb",
        "lose 1",
        "radio up",
        "network down",
        "console info",
        "host up",
        "dial close",
        "gauges CPU 1",
        "broker up",
        "assistant online",
    ];
    let first_words: Vec<&str> = lines
        .iter()
        .filter_map(|line| line.split(' ').next())
        .collect();
    assert_eq!(first_words, COMMANDS);
    for line in lines {
        assert_eq!(parse(line).map(|steps| steps.len()), Ok(1), "{line}");
    }
}

#[test]
fn a_console_line_types_the_rest_of_its_line_with_each_written_tab_as_a_tab() {
    assert_eq!(
        parse("console wifi join home\\tcorrect horse  \n  console info\nconsole\n").as_deref(),
        Ok([
            Step::Console("wifi join home\tcorrect horse  ".to_owned()),
            Step::Console("info".to_owned()),
            Step::Console(String::new()),
        ]
        .as_slice())
    );
}

#[test]
fn a_faulty_line_fails_with_its_number_and_its_reason() {
    for (text, line, reason) in [
        ("link up\nspin cw\n", 2, Reason::Unknown),
        ("Wait 5\n", 1, Reason::Unknown),
        ("wait\n", 1, Reason::Missing),
        ("wait 5 6\n", 1, Reason::Surplus),
        ("wait five\n", 1, Reason::Malformed),
        ("wait +5\n", 1, Reason::Malformed),
        ("wait -5\n", 1, Reason::Malformed),
        ("wait 5ms\n", 1, Reason::Malformed),
        ("wait 99999999999\n", 1, Reason::Range),
        ("wait 0\n", 1, Reason::Range),
        ("turn\n", 1, Reason::Missing),
        ("turn up\n", 1, Reason::Malformed),
        ("turn cw 0\n", 1, Reason::Range),
        ("turn cw 2 3\n", 1, Reason::Surplus),
        ("press\n", 1, Reason::Missing),
        ("press enter\n", 1, Reason::Malformed),
        ("press boot power\n", 1, Reason::Surplus),
        ("link\n", 1, Reason::Missing),
        ("link sideways\n", 1, Reason::Malformed),
        ("touch 1\n", 1, Reason::Missing),
        ("touch 466 0\n", 1, Reason::Range),
        ("touch 0 466\n", 1, Reason::Range),
        ("lift now\n", 1, Reason::Surplus),
        ("tap 1 2 3\n", 1, Reason::Surplus),
        ("swipe 0 0 10 10\n", 1, Reason::Missing),
        ("swipe 0 0 10 466 50\n", 1, Reason::Range),
        ("battery\n", 1, Reason::Missing),
        ("battery 50\n", 1, Reason::Missing),
        ("battery 50 full\n", 1, Reason::Malformed),
        ("battery soon\n", 1, Reason::Malformed),
        ("battery silent\n", 1, Reason::Malformed),
        ("battery 101 idle\n", 1, Reason::Range),
        ("battery 50 idle now\n", 1, Reason::Surplus),
        ("battery absent now\n", 1, Reason::Surplus),
        ("tilt left\n", 1, Reason::Surplus),
        ("fail\n", 1, Reason::Missing),
        ("fail motor\n", 1, Reason::Malformed),
        ("fail usb now\n", 1, Reason::Surplus),
        ("lose\n", 1, Reason::Missing),
        ("lose some\n", 1, Reason::Malformed),
        ("lose 0\n", 1, Reason::Range),
        ("lose 3 4\n", 1, Reason::Surplus),
        ("radio\n", 1, Reason::Missing),
        ("radio sideways\n", 1, Reason::Malformed),
        ("radio up now\n", 1, Reason::Surplus),
        ("network\n", 1, Reason::Missing),
        ("network off\n", 1, Reason::Malformed),
        ("network down now\n", 1, Reason::Surplus),
        ("# first\n\n\nwait x\n", 4, Reason::Malformed),
    ] {
        assert_eq!(parse(text), Err(ScriptFault { line, reason }), "{text:?}");
    }
}

#[test]
fn each_range_takes_its_bounds_and_nothing_past_them() {
    let side = 465;
    for (accepted, rejected) in [
        (
            format!("wait {LONGEST_WAIT_MS}"),
            format!("wait {}", LONGEST_WAIT_MS + 1),
        ),
        (
            format!("turn cw {MOST_DETENTS}"),
            format!("turn cw {}", MOST_DETENTS + 1),
        ),
        (
            format!("touch {side} {side}"),
            format!("touch {} {side}", side + 1),
        ),
        (
            format!("tap {side} {side}"),
            format!("tap {side} {}", side + 1),
        ),
        (
            format!("swipe 0 0 1 1 {SHORTEST_SWIPE_MS}"),
            format!("swipe 0 0 1 1 {}", SHORTEST_SWIPE_MS - 1),
        ),
        (
            format!("swipe 0 0 1 1 {LONGEST_SWIPE_MS}"),
            format!("swipe 0 0 1 1 {}", LONGEST_SWIPE_MS + 1),
        ),
        ("battery 100 idle".to_owned(), "battery 101 idle".to_owned()),
        (
            format!("lose {MOST_LOST}"),
            format!("lose {}", MOST_LOST + 1),
        ),
    ] {
        assert_eq!(
            parse(&accepted).map(|steps| steps.len()),
            Ok(1),
            "{accepted}"
        );
        assert_eq!(
            parse(&rejected),
            Err(ScriptFault {
                line: 1,
                reason: Reason::Range
            }),
            "{rejected}"
        );
    }
}

#[test]
fn a_script_holds_its_line_limit_and_no_line_more() {
    let full = "lift\n".repeat(LINES);
    assert_eq!(parse(&full).map(|steps| steps.len()), Ok(LINES));
    let comments = "# note\n".repeat(LINES);
    assert_eq!(parse(&comments), Ok(Vec::new()));
    assert_eq!(
        parse(&format!("{full}lift\n")),
        Err(ScriptFault {
            line: LINES + 1,
            reason: Reason::Lines
        })
    );
    assert_eq!(
        parse(&format!("{comments}\n")),
        Err(ScriptFault {
            line: LINES + 1,
            reason: Reason::Lines
        })
    );
}

#[test]
fn a_fault_names_its_line_for_a_person() {
    let fault = ScriptFault {
        line: 7,
        reason: Reason::Unknown,
    };
    assert_eq!(fault.to_string(), "script line 7 names no command");
}

use device_core::host::{Dial, DialFault};
use knobctl::{
    client::Answer,
    dial::{DialWordsFault, line, request},
};

fn dial(label: &[u8], lowest: i16, highest: i16, value: i16) -> Dial {
    Dial::new(label, lowest, highest, value)
        .unwrap_or_else(|fault| unreachable!("the test dial is valid: {fault:?}"))
}

#[test]
fn the_dial_words_name_the_label_the_value_and_the_bounds_and_default_to_0_to_100_at_the_lowest() {
    assert_eq!(request(&["--label", "Lamp"]), Ok(dial(b"Lamp", 0, 100, 0)));
    assert_eq!(
        request(&[
            "--value",
            "21",
            "--label",
            "Room temp",
            "--max",
            "40",
            "--min",
            "-20"
        ]),
        Ok(dial(b"Room temp", -20, 40, 21)),
        "the options come in any order"
    );
    assert_eq!(
        request(&["--label", "Fan", "--min", "10"]),
        Ok(dial(b"Fan", 10, 100, 10)),
        "the value starts at the lowest bound"
    );
}

#[test]
fn the_dial_words_refuse_a_missing_label_an_unknown_option_and_a_dial_that_the_core_refuses() {
    let usage: [&[&str]; 8] = [
        &[],
        &["--label"],
        &["--value", "3"],
        &["--label", "A", "--size", "3"],
        &["--label", "A", "--value", "x"],
        &["--label", "A", "--value", "40000"],
        &["--label", "A", "--label", "B"],
        &["--label", "A", "extra"],
    ];
    for words in usage {
        assert!(
            matches!(request(words), Err(DialWordsFault::Usage(_))),
            "{words:?}"
        );
    }
    assert_eq!(
        request(&["--label", "A", "--min", "5", "--max", "5"]),
        Err(DialWordsFault::Dial(DialFault::Bounds))
    );
    assert_eq!(
        request(&["--label", "A", "--value", "101"]),
        Err(DialWordsFault::Dial(DialFault::Value))
    );
    assert_eq!(
        request(&["--label", "Thirteen char"]),
        Err(DialWordsFault::Dial(DialFault::Label))
    );
}

#[test]
fn a_line_names_each_turn_with_its_direction_and_value_and_each_tap_and_a_close_ends_the_lines() {
    assert_eq!(
        line(&Answer::Turned {
            clockwise: true,
            value: 31
        }),
        Some("turn +1 31".to_owned())
    );
    assert_eq!(
        line(&Answer::Turned {
            clockwise: false,
            value: -5
        }),
        Some("turn -1 -5".to_owned())
    );
    assert_eq!(line(&Answer::Tapped { value: 7 }), Some("tap 7".to_owned()));
    assert_eq!(line(&Answer::Closed), None);
    assert_eq!(line(&Answer::Shown), None);
}

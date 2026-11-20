use device_core::host::{Dial, DialFault, Gauge, GaugeLabel, Gauges, HostGauges};

fn dial(lowest: i16, highest: i16, value: i16) -> Dial {
    Dial::new(b"Volume", lowest, highest, value)
        .unwrap_or_else(|fault| unreachable!("the test dial is valid: {fault:?}"))
}

#[test]
fn a_dial_takes_a_label_of_a_profile_name_and_a_value_between_bounds_below_one_another() {
    let taken = Dial::new(b"Room temp", -20, 40, 21);
    assert_eq!(
        taken.map(|dial| {
            (
                dial.label().as_str().to_owned(),
                dial.lowest(),
                dial.highest(),
                dial.value(),
            )
        }),
        Ok(("Room temp".to_owned(), -20, 40, 21))
    );
    assert!(Dial::new(&[b'~'; 12], i16::MIN, i16::MAX, i16::MIN).is_ok());
    assert!(Dial::new(b" ", i16::MIN, i16::MAX, i16::MAX).is_ok());
    let labels: [&[u8]; 6] = [
        b"",
        &[b'a'; 13],
        &[0x1F],
        &[b'a', 0x7F],
        &[0xC3, 0xA9],
        &[0xFF],
    ];
    for label in labels {
        assert_eq!(
            Dial::new(label, 0, 100, 0),
            Err(DialFault::Label),
            "{label:02x?}"
        );
    }
    assert_eq!(Dial::new(b"A", 5, 5, 5), Err(DialFault::Bounds));
    assert_eq!(Dial::new(b"A", 6, 5, 5), Err(DialFault::Bounds));
    assert_eq!(Dial::new(b"A", 0, 100, -1), Err(DialFault::Value));
    assert_eq!(Dial::new(b"A", 0, 100, 101), Err(DialFault::Value));
    assert_eq!(
        Dial::new(b"", 6, 5, 200),
        Err(DialFault::Label),
        "the label comes first"
    );
    assert_eq!(
        Dial::new(b"A", 6, 5, 200),
        Err(DialFault::Bounds),
        "the bounds come before the value"
    );
}

#[test]
fn a_detent_moves_the_value_by_one_and_a_detent_at_a_bound_keeps_it() {
    let middle = dial(0, 100, 30);
    assert_eq!(
        middle.turned(true),
        (dial(0, 100, 31), true),
        "clockwise adds one"
    );
    assert_eq!(
        middle.turned(false),
        (dial(0, 100, 29), true),
        "counterclockwise takes one"
    );
    let top = dial(0, 100, 100);
    assert_eq!(top.turned(true), (top, false), "the highest bound holds");
    assert_eq!(top.turned(false), (dial(0, 100, 99), true));
    let bottom = dial(0, 100, 0);
    assert_eq!(
        bottom.turned(false),
        (bottom, false),
        "the lowest bound holds"
    );
    let widest = dial(i16::MIN, i16::MAX, i16::MAX);
    assert_eq!(widest.turned(true), (widest, false));
    let widest = dial(i16::MIN, i16::MAX, i16::MIN);
    assert_eq!(widest.turned(false), (widest, false));
}

#[test]
fn a_value_from_the_host_takes_the_nearer_bound_outside_the_bounds() {
    let shown = dial(0, 100, 30);
    assert_eq!(shown.with_value(55), dial(0, 100, 55));
    assert_eq!(shown.with_value(-5), dial(0, 100, 0));
    assert_eq!(shown.with_value(i16::MAX), dial(0, 100, 100));
    assert_eq!(shown.with_value(100), dial(0, 100, 100));
}

#[test]
fn the_share_of_a_dial_runs_from_zero_at_the_lowest_bound_to_100_at_the_highest() {
    assert_eq!(dial(0, 100, 0).share(), 0);
    assert_eq!(dial(0, 100, 30).share(), 30);
    assert_eq!(dial(0, 100, 100).share(), 100);
    assert_eq!(dial(-20, 40, 10).share(), 50);
    assert_eq!(dial(0, 3, 2).share(), 66, "the share rounds down");
    assert_eq!(dial(i16::MIN, i16::MAX, 0).share(), 50);
    assert_eq!(dial(i16::MIN, i16::MAX, i16::MAX).share(), 100);
}

fn gauge(label: &[u8], percent: u8) -> Gauge {
    Gauge::new(label, percent).unwrap_or_else(|| unreachable!("the test gauge is valid"))
}

#[test]
fn a_gauge_takes_a_short_label_and_a_percentage_and_a_host_gives_one_to_four() {
    assert_eq!(GaugeLabel::CAPACITY, 8);
    assert_eq!(
        GaugeLabel::new(b"Swap use").map(|label| label.as_str().to_owned()),
        Some("Swap use".to_owned())
    );
    let labels: [&[u8]; 5] = [
        b"",
        b"Swap used",
        &[0x1F],
        &[b'C', 0x7F],
        &[0xE2, 0x82, 0xAC],
    ];
    for label in labels {
        assert_eq!(GaugeLabel::new(label), None, "{label:02x?}");
    }
    assert_eq!(Gauge::new(b"CPU", 101), None);
    assert_eq!(gauge(b"CPU", 100).percent(), 100);
    assert_eq!(gauge(b"CPU", 0).label().as_str(), "CPU");
    assert_eq!(Gauges::new(&[]), None);
    assert_eq!(Gauges::new(&[gauge(b"A", 1); 5]), None);
    let four = [
        gauge(b"CPU", 37),
        gauge(b"Memory", 52),
        gauge(b"Disk", 0),
        gauge(b"GPU", 100),
    ];
    assert_eq!(
        Gauges::new(&four).map(|gauges| gauges.as_slice().to_vec()),
        Some(four.to_vec())
    );
}

#[test]
fn the_gauges_of_a_host_that_left_stay_marked_until_a_host_gives_new_ones() {
    let first = Gauges::new(&[gauge(b"CPU", 37)]);
    let second = Gauges::new(&[gauge(b"CPU", 12), gauge(b"Memory", 70)]);
    let (Some(first), Some(second)) = (first, second) else {
        unreachable!("the test gauges are valid");
    };
    assert_eq!(HostGauges::Unset.left(), HostGauges::Unset);
    let live = HostGauges::Unset.given(first);
    assert_eq!(live, HostGauges::Live(first));
    assert_eq!(live.left(), HostGauges::Left(first));
    assert_eq!(live.left().left(), HostGauges::Left(first));
    assert_eq!(live.left().given(second), HostGauges::Live(second));
    assert_eq!(live.given(second), HostGauges::Live(second));
}

use p4knob_bsp::link::{Delivery, LinkWatch, Outcome};

/// Reads the port until the watch reports no change, and returns the changes in order.
fn changes(watch: &mut LinkWatch, ready: bool, downs: u32) -> Vec<bool> {
    let mut seen = Vec::new();
    for _ in 0..8 {
        match watch.change(ready, downs) {
            Some(up) => seen.push(up),
            None => return seen,
        }
    }
    seen
}

#[test]
fn a_ready_port_brings_the_link_up_once() {
    let mut watch = LinkWatch::new();
    assert!(!watch.up());
    assert_eq!(changes(&mut watch, false, 0), []);
    assert_eq!(changes(&mut watch, true, 0), [true]);
    assert!(watch.up());
    assert_eq!(changes(&mut watch, true, 0), [], "an up repeated");
    assert_eq!(changes(&mut watch, false, 1), [false]);
    assert_eq!(changes(&mut watch, false, 1), [], "a down repeated");
    assert_eq!(watch, {
        let mut down = LinkWatch::new();
        let _ = changes(&mut down, true, 0);
        let _ = changes(&mut down, false, 1);
        down
    });
    assert_eq!(LinkWatch::default(), LinkWatch::new());
}

#[test]
fn a_departure_and_a_return_between_two_reads_show_as_a_down_and_an_up() {
    let mut watch = LinkWatch::new();
    assert_eq!(changes(&mut watch, true, 0), [true]);
    assert_eq!(changes(&mut watch, true, 1), [false, true]);
    assert_eq!(watch.downs(), 1);
    assert_eq!(changes(&mut watch, true, 3), [false, true]);
    assert_eq!(changes(&mut watch, true, 3), []);
    assert_eq!(
        changes(&mut watch, true, u32::MAX),
        [false, true],
        "the count may wrap"
    );
    assert_eq!(changes(&mut watch, true, 0), [false, true]);
}

#[test]
fn a_port_that_goes_down_without_a_count_still_shows_a_down() {
    let mut watch = LinkWatch::new();
    assert_eq!(changes(&mut watch, true, 5), [true]);
    assert_eq!(changes(&mut watch, false, 5), [false]);
    assert_eq!(changes(&mut watch, true, 5), [true]);
}

#[test]
fn a_lost_report_shows_a_down_on_a_link_that_is_up() {
    let mut watch = LinkWatch::new();
    assert_eq!(changes(&mut watch, true, 0), [true]);
    watch.lose();
    assert_eq!(changes(&mut watch, true, 0), [false, true]);
    assert_eq!(changes(&mut watch, true, 0), []);

    let mut down = LinkWatch::new();
    down.lose();
    assert_eq!(
        changes(&mut down, false, 0),
        [],
        "a lost report on a link that is down showed a change"
    );
    assert_eq!(changes(&mut down, true, 0), [true]);
    assert_eq!(
        changes(&mut down, true, 0),
        [],
        "the loss outlived its down"
    );
}

#[test]
fn a_delivery_ends_with_a_taken_report_or_a_loss() {
    let delivery = Delivery::new(10, 3, 1);
    assert_eq!(delivery.outcome(10, 3, 1), Outcome::Pending);
    assert_eq!(delivery.outcome(11, 3, 1), Outcome::Taken);
    assert_eq!(
        delivery.outcome(10, 4, 1),
        Outcome::Lost,
        "a link that went down before the host took the report"
    );
    assert_eq!(
        delivery.outcome(10, 3, 2),
        Outcome::Lost,
        "a report that the bus failed"
    );
    assert_eq!(
        delivery.outcome(11, 4, 1),
        Outcome::Taken,
        "a report that the host took before the link went down"
    );
    assert_eq!(
        Delivery::new(u32::MAX, 0, 0).outcome(0, 0, 0),
        Outcome::Taken,
        "the count may wrap"
    );
}

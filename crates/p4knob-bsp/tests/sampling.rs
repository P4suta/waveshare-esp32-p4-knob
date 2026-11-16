use device_core::time::Micros;
use p4knob_bsp::sampling::{Forward, Offer, Settle};

/// Offers each level to the rule with a queue that takes every due sample, and returns which samples entered.
fn entered(settle_samples: u32, levels: &[u8]) -> Vec<bool> {
    let mut rule = Settle::new(settle_samples);
    levels
        .iter()
        .map(|level| {
            let due = rule.due(*level);
            if due {
                rule.took(*level);
            }
            due
        })
        .collect()
}

#[test]
fn the_first_sample_enters_with_the_settle_samples_after_it() {
    assert_eq!(
        entered(3, &[0; 7]),
        [true, true, true, true, false, false, false]
    );
    assert_eq!(entered(0, &[0; 3]), [true, false, false]);
}

#[test]
fn a_changed_sample_enters_with_the_settle_samples_after_it() {
    assert_eq!(
        entered(2, &[0, 0, 0, 0, 1, 1, 1, 1, 1]),
        [true, true, true, false, true, true, true, false, false]
    );
}

#[test]
fn a_change_within_the_settle_samples_starts_them_again() {
    assert_eq!(
        entered(2, &[0, 0, 0, 0, 1, 0, 0, 0, 0]),
        [true, true, true, false, true, true, true, true, false]
    );
}

#[test]
fn an_unchanged_sample_after_the_settle_samples_stays_out() {
    let entered = entered(2, &[1; 1_000]);
    assert_eq!(entered.iter().filter(|entered| **entered).count(), 3);
    assert_eq!(entered[..4], [true, true, true, false]);
}

#[test]
fn a_sample_without_room_counts_as_none() {
    let mut rule = Settle::new(2);
    for _ in 0..3 {
        assert!(rule.due(0));
        rule.took(0);
    }
    assert!(!rule.due(0));

    for _ in 0..5 {
        assert!(rule.due(1), "a changed sample without room has to stay due");
    }
    for _ in 0..3 {
        assert!(rule.due(1), "the settle samples have to follow in full");
        rule.took(1);
    }
    assert!(!rule.due(1));

    assert!(rule.due(0));
    rule.took(0);
    for _ in 0..4 {
        assert!(rule.due(0), "a settle sample without room has to stay due");
    }
    rule.took(0);
    rule.took(0);
    assert!(!rule.due(0));

    assert!(rule.due(1));
    assert!(
        !rule.due(0),
        "levels that returned to the taken ones while the queue was full leave nothing due"
    );
}

#[test]
fn an_offer_reaches_the_queue_for_a_due_sample_alone_and_counts_a_refusal_as_lost() {
    let mut rule = Settle::new(1);
    let mut asked = 0;
    let room = |asked: &mut u32| {
        *asked += 1;
        true
    };
    assert_eq!(rule.offer(0, || room(&mut asked)), Offer::Taken);
    assert_eq!(rule.offer(0, || room(&mut asked)), Offer::Taken);
    assert_eq!(rule.offer(0, || room(&mut asked)), Offer::Skipped);
    assert_eq!(asked, 2, "a sample that is not due reached the queue");
    assert_eq!(rule.offer(1, || false), Offer::Lost);
    assert_eq!(rule.offer(1, || false), Offer::Lost);
    assert_eq!(rule.offer(1, || true), Offer::Taken);
    assert_eq!(
        rule.offer(1, || true),
        Offer::Taken,
        "the settle sample has to follow a sample that found room late"
    );
    assert_eq!(rule.offer(1, || true), Offer::Skipped);
}

#[test]
fn the_clock_gives_no_earlier_instant_and_runs_on_after_a_step_back() {
    let mut clock = Forward::new();
    let timer = [100, 250, 240, 10, 251, 251, 5_000_000, 4_000_000, 4_000_001];
    let given: Vec<u64> = timer
        .iter()
        .map(|reading| clock.at(Micros(*reading)).0)
        .collect();
    assert_eq!(
        given,
        [
            100, 250, 250, 250, 491, 491, 5_000_240, 5_000_240, 5_000_241
        ],
        "a step back repeats one instant, and the clock then follows the timer again"
    );
    assert_eq!(Forward::default(), Forward::new());
}

#[test]
fn the_clock_names_the_timer_reading_of_an_instant() {
    let mut clock = Forward::new();
    assert_eq!(clock.timer(Micros(700)), Micros(700));
    assert_eq!(clock.at(Micros(1_000)), Micros(1_000));
    assert_eq!(clock.at(Micros(400)), Micros(1_000));
    assert_eq!(
        clock.timer(Micros(1_500)),
        Micros(900),
        "a wait of 500 after the step back has to end 500 after the reading of that time"
    );
    assert_eq!(clock.at(Micros(900)), Micros(1_500));
    assert_eq!(
        clock.timer(Micros(100)),
        Micros(0),
        "an instant before the start of the timer names its start"
    );
}

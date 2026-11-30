use p4knob_bsp::load::{IdleReading, idle_permille};

const fn reading(at_us: u64, idle_us: u64) -> IdleReading {
    IdleReading { at_us, idle_us }
}

#[test]
fn an_idle_task_that_ran_the_whole_interval_gives_a_thousand() {
    assert_eq!(
        idle_permille(reading(1_000, 500), reading(1_501_000, 1_500_500)),
        Some(1_000)
    );
}

#[test]
fn an_idle_task_that_never_ran_gives_zero() {
    assert_eq!(
        idle_permille(reading(1_000, 500), reading(1_501_000, 500)),
        Some(0)
    );
}

#[test]
fn a_share_rounds_down_to_whole_thousandths() {
    assert_eq!(
        idle_permille(reading(0, 0), reading(3_000, 2_999)),
        Some(999)
    );
    assert_eq!(idle_permille(reading(0, 0), reading(3, 1)), Some(333));
}

#[test]
fn an_empty_interval_or_a_clock_that_ran_backward_gives_no_share() {
    assert_eq!(idle_permille(reading(5, 0), reading(5, 0)), None);
    assert_eq!(idle_permille(reading(9, 0), reading(5, 0)), None);
}

#[test]
fn an_idle_run_that_spans_the_earlier_reading_gives_a_thousand() {
    assert_eq!(idle_permille(reading(0, 0), reading(100, 150)), Some(1_000));
}

#[test]
fn an_idle_counter_that_ran_backward_gives_no_share() {
    assert_eq!(idle_permille(reading(0, 50), reading(100, 10)), None);
}

#[test]
fn the_largest_readings_give_a_share_without_an_overflow() {
    assert_eq!(
        idle_permille(reading(0, 0), reading(u64::MAX, u64::MAX / 2)),
        Some(499)
    );
}

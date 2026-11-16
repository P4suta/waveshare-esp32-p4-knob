use device_core::{
    time::Micros,
    tools::{Countdown, Focus, Phase, Stopwatch, TimeOfDay, WallClock},
};

const SECOND: u64 = 1_000_000;
const MINUTE: u64 = 60 * SECOND;
const START: u64 = 100 * SECOND;

const fn at(offset: u64) -> Micros {
    Micros(START + offset)
}

#[test]
fn a_countdown_runs_down_pauses_and_alerts_once_at_zero() {
    let mut countdown = Countdown::new(3 * SECOND);
    assert!(!countdown.running());
    countdown.start(at(0));
    assert!(!countdown.advance(at(SECOND)));
    assert_eq!(countdown.left_us(), 2 * SECOND);
    countdown.pause(at(3 * SECOND / 2));
    assert_eq!(countdown.left_us(), 3 * SECOND / 2);
    assert!(
        !countdown.advance(at(5 * SECOND)),
        "a paused countdown keeps its time"
    );
    assert_eq!(countdown.left_us(), 3 * SECOND / 2);
    countdown.start(at(5 * SECOND));
    assert!(
        countdown.advance(at(7 * SECOND)),
        "the countdown reaches zero"
    );
    assert_eq!(countdown.left_us(), 0);
    assert!(!countdown.running());
    assert!(!countdown.advance(at(8 * SECOND)), "the alert comes once");
    countdown.start(at(9 * SECOND));
    assert_eq!(
        countdown.left_us(),
        3 * SECOND,
        "a finished countdown starts from its set time"
    );
    countdown.set(MINUTE);
    assert!(!countdown.running(), "a new time stops the countdown");
    assert_eq!((countdown.set_us(), countdown.left_us()), (MINUTE, MINUTE));
}

#[test]
fn a_backward_instant_adds_no_time_to_a_countdown_or_a_stopwatch() {
    let mut countdown = Countdown::new(MINUTE);
    countdown.start(at(10 * SECOND));
    assert!(!countdown.advance(at(5 * SECOND)));
    assert_eq!(countdown.left_us(), MINUTE);
    assert!(!countdown.advance(at(21 * SECOND / 2)));
    assert_eq!(countdown.left_us(), MINUTE - SECOND / 2);

    let mut stopwatch = Stopwatch::new();
    stopwatch.start(at(10 * SECOND));
    stopwatch.advance(at(5 * SECOND));
    stopwatch.advance(at(21 * SECOND / 2));
    assert_eq!(stopwatch.elapsed_us(), SECOND / 2);
}

#[test]
fn a_stopwatch_counts_up_keeps_its_time_while_paused_and_resets() {
    let mut stopwatch = Stopwatch::new();
    stopwatch.start(at(0));
    stopwatch.advance(at(2 * SECOND));
    assert_eq!(stopwatch.elapsed_us(), 2 * SECOND);
    stopwatch.pause(at(3 * SECOND));
    stopwatch.advance(at(9 * SECOND));
    assert_eq!(stopwatch.elapsed_us(), 3 * SECOND);
    assert!(!stopwatch.running());
    stopwatch.start(at(10 * SECOND));
    stopwatch.advance(at(11 * SECOND));
    assert_eq!(stopwatch.elapsed_us(), 4 * SECOND);
    stopwatch.reset();
    assert_eq!(stopwatch.elapsed_us(), 0);
    assert!(!stopwatch.running());
}

#[test]
fn a_focus_cycle_rests_after_each_work_and_long_after_every_fourth() {
    let mut focus = Focus::new();
    assert_eq!((focus.phase(), focus.left_us()), (Phase::Work, 25 * MINUTE));
    let mut now = 0;
    let mut phases = Vec::new();
    for _ in 0..8 {
        focus.start(at(now));
        now += focus.left_us();
        assert!(focus.advance(at(now)), "{:?} ends", focus.phase());
        assert!(!focus.running(), "the next phase waits for a start");
        phases.push((focus.phase(), focus.left_us() / MINUTE));
    }
    assert_eq!(
        phases,
        [
            (Phase::Rest, 5),
            (Phase::Work, 25),
            (Phase::Rest, 5),
            (Phase::Work, 25),
            (Phase::Rest, 5),
            (Phase::Work, 25),
            (Phase::LongRest, 15),
            (Phase::Work, 25),
        ]
    );
    assert_eq!(focus.works(), 4);
    focus.skip();
    assert_eq!(focus.phase(), Phase::Rest, "a skip ends the work as done");
    assert_eq!(focus.works(), 5);
}

#[test]
fn a_wall_clock_gives_the_local_time_that_the_host_set() {
    let mut clock = WallClock::new();
    assert_eq!(clock.local(at(0)), None);
    // 2026-11-16 12:34:56 universal time.
    clock.set(1_794_832_496, 540, at(0));
    assert_eq!(
        clock.local(at(10 * SECOND)),
        Some(TimeOfDay {
            hour: 21,
            minute: 35,
            second: 6
        })
    );
    clock.set(1_794_787_200, -300, at(0));
    assert_eq!(
        clock.local(at(SECOND)),
        Some(TimeOfDay {
            hour: 19,
            minute: 0,
            second: 1
        }),
        "a negative offset reaches the evening before"
    );
    clock.set(1_794_787_200, 0, at(10 * SECOND));
    assert_eq!(
        clock.local(at(5 * SECOND)),
        Some(TimeOfDay {
            hour: 0,
            minute: 0,
            second: 0
        }),
        "an instant before the setting gives the set time"
    );
}

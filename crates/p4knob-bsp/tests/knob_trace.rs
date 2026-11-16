use device_core::{
    input::knob::{KnobDecoder, KnobSample, KnobStep},
    time::Micros,
};
use p4knob_bsp::{
    sampling::{Forward, Offer, Settle},
    timing::{KNOB_SAMPLE_US, KNOB_SETTLE_SAMPLES, TUNING},
};

const START_US: u64 = 40_000_000;
const BURSTS: usize = 4;
const DETENTS_IN_A_BURST: usize = 5;
/// The reads of one detent with its switch closed, which last 6 ms.
const CLOSED_READS: usize = 12;
/// The reads between two detents of a burst, which last 14 ms.
const OPEN_READS: usize = 28;
/// The reads of the pause after a burst, which last half a second.
const PAUSE_READS: usize = 1_000;

/// The reads before the first detent, so the decoder starts from an open switch.
const REST_READS: usize = 100;

/// The level of the clockwise switch at each read of a knob that rests and then turns in bursts.
fn trace() -> Vec<bool> {
    let detent = [[true; CLOSED_READS].as_slice(), &[false; OPEN_READS]].concat();
    let burst = [
        detent.repeat(DETENTS_IN_A_BURST),
        Vec::from([false; PAUSE_READS]),
    ]
    .concat();
    [Vec::from([false; REST_READS]), burst.repeat(BURSTS)].concat()
}

/// What the decoder of the core makes of the trace behind the clock rule and the settle rule.
struct Decoded {
    steps: usize,
    queued: usize,
    reads: usize,
}

/// Reads the trace with a timer that gives `timer(read)` at each read.
fn decoded(timer: impl Fn(usize) -> u64) -> Decoded {
    let mut clock = Forward::new();
    let mut rule = Settle::new(KNOB_SETTLE_SAMPLES);
    let mut decoder = KnobDecoder::new(TUNING.knob);
    let trace = trace();
    let (mut steps, mut queued) = (0, 0);
    for (read, closed) in trace.iter().copied().enumerate() {
        let at = clock.at(Micros(timer(read)));
        if rule.offer((closed, false), || true) == Offer::Taken {
            queued += 1;
            let (next, step) = decoder.sample(KnobSample {
                at,
                clockwise_closed: closed,
                counterclockwise_closed: false,
            });
            decoder = next;
            assert_ne!(step, Some(KnobStep::Counterclockwise));
            steps += usize::from(step.is_some());
        }
    }
    Decoded {
        steps,
        queued,
        reads: trace.len(),
    }
}

/// The reading of a timer that never steps back.
fn steady(read: usize) -> u64 {
    START_US + u64::try_from(read).unwrap_or(u64::MAX) * u64::from(KNOB_SAMPLE_US)
}

#[test]
fn a_turning_knob_gives_one_step_for_each_detent_behind_the_settle_rule() {
    let decoded = decoded(steady);
    assert_eq!(decoded.steps, BURSTS * DETENTS_IN_A_BURST);
    assert!(
        decoded.queued * 2 < decoded.reads,
        "the settle rule queued {} of {} reads",
        decoded.queued,
        decoded.reads
    );
}

#[test]
fn a_timer_that_steps_back_by_seconds_loses_no_detent() {
    let detent = CLOSED_READS + OPEN_READS;
    let burst = DETENTS_IN_A_BURST * detent + PAUSE_READS;
    let steps_back = [
        REST_READS + DETENTS_IN_A_BURST * detent + PAUSE_READS / 2,
        REST_READS + burst + 2 * detent + CLOSED_READS / 2,
        REST_READS + 2 * burst + 3 * detent + CLOSED_READS + OPEN_READS / 2,
    ];
    let disturbed = |read: usize| {
        let back = steps_back.iter().filter(|step| **step <= read).count();
        steady(read) - 3_000_000 * u64::try_from(back).unwrap_or(0)
    };
    assert!(disturbed(steps_back[0]) < disturbed(steps_back[0] - 1));
    assert_eq!(decoded(disturbed).steps, BURSTS * DETENTS_IN_A_BURST);
}

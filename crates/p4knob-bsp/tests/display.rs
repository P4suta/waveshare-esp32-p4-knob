use device_core::time::Micros;
use p4knob_bsp::display::{COPY_LIMIT_US, Copied, FrameCopy};

#[test]
fn a_copy_that_ends_within_its_limit_is_done_and_frees_the_frame() {
    let mut copy = FrameCopy::Idle;
    assert_eq!(copy.look(false, Micros(0)), Copied::Done, "no copy runs");
    copy.start(Micros(1_000));
    assert_eq!(copy.look(false, Micros(4_000)), Copied::Running);
    assert_eq!(copy.look(true, Micros(5_000)), Copied::Done);
    assert_eq!(copy, FrameCopy::Idle);
}

#[test]
fn a_copy_that_outlasts_its_limit_holds_the_frame_until_its_late_end() {
    let mut copy = FrameCopy::Idle;
    copy.start(Micros(1_000));
    assert_eq!(
        copy.look(false, Micros(1_000 + COPY_LIMIT_US - 1)),
        Copied::Running
    );
    assert_eq!(
        copy.look(false, Micros(1_000 + COPY_LIMIT_US)),
        Copied::Stuck,
        "the present faults at the limit"
    );
    assert_eq!(
        copy.look(false, Micros(1_000 + 50 * COPY_LIMIT_US)),
        Copied::Stuck,
        "no write and no second copy meet the copy that still runs"
    );
    assert_eq!(
        copy.look(true, Micros(1_000 + 60 * COPY_LIMIT_US)),
        Copied::Done,
        "the late end frees the frame"
    );
    assert_eq!(copy.look(false, Micros(0)), Copied::Done);
}

#[test]
fn a_clock_that_stepped_back_counts_no_wait_of_a_copy() {
    let mut copy = FrameCopy::Idle;
    copy.start(Micros(5 * COPY_LIMIT_US));
    assert_eq!(copy.look(false, Micros(COPY_LIMIT_US)), Copied::Running);
    assert_eq!(copy.look(false, Micros(6 * COPY_LIMIT_US)), Copied::Stuck);
}

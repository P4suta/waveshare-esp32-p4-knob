use crate::support::{Bench, Key, Rig, Turn, fakes};
use device_core::{
    binding::{Action, Layer, LayerChange, Name, Profile, Trigger},
    hid::{Axis, ConsumerReport, ConsumerUsage, PointerReport, Report, ReportId},
    input::contact::Point,
    registry::DESK,
};
use device_runtime::{ports::LinkLost, run};
use p4knob_bsp::timing::TUNING;
use std::{io, pin::pin};

const fn name(text: &str) -> Name {
    match Name::new(text) {
        Some(name) => name,
        None => unreachable!(),
    }
}

/// A home layer and a temporary layer that the boot key enters.
const BRIEF: Profile = match Profile::new(
    name("Brief"),
    &[
        Layer::new(name("Home"))
            .bind(
                Trigger::Clockwise,
                Action::Consumer(ConsumerUsage::VOLUME_INCREMENT),
            )
            .bind(Trigger::BootKey, Action::Layer(LayerChange::Next)),
        Layer::new(name("Brief")).temporary().bind(
            Trigger::Clockwise,
            Action::Consumer(ConsumerUsage::SCAN_NEXT_TRACK),
        ),
    ],
    &[],
    0,
) {
    Ok(profile) => profile,
    Err(_) => unreachable!(),
};

/// A layer whose gestures each send their own usage, and a second layer that a path gesture enters.
const GESTURES: Profile = match Profile::new(
    name("Gestures"),
    &[
        Layer::new(name("Home"))
            .bind(
                Trigger::Clockwise,
                Action::Consumer(ConsumerUsage::VOLUME_INCREMENT),
            )
            .bind(
                Trigger::HeldClockwise,
                Action::Consumer(ConsumerUsage::SCAN_NEXT_TRACK),
            )
            .bind(Trigger::Tap, Action::Consumer(ConsumerUsage::MUTE))
            .bind(
                Trigger::LongPress,
                Action::Consumer(ConsumerUsage::PLAY_PAUSE),
            )
            .bind(Trigger::SwipeLeft, Action::Layer(LayerChange::Next)),
        Layer::new(name("Other"))
            .bind(
                Trigger::Clockwise,
                Action::Consumer(ConsumerUsage::SCAN_PREVIOUS_TRACK),
            )
            .bind(Trigger::SwipeRight, Action::Layer(LayerChange::Previous)),
    ],
    &[],
    0,
) {
    Ok(profile) => profile,
    Err(_) => unreachable!(),
};

const CENTER: Point = Point { x: 233, y: 233 };
/// How long the bench waits for the controller to start before a finger arrives.
const CONTROLLER_START_US: u64 = 200_000;

/// The reports that a new link sends before any stroke.
const RELEASES: [Report; 3] = [
    Report::released(ReportId::Keyboard),
    Report::released(ReportId::Consumer),
    Report::released(ReportId::Pointer),
];

const fn pressed(usage: ConsumerUsage) -> Report {
    Report::Consumer(ConsumerReport::pressed(usage))
}

fn stroke(usage: ConsumerUsage) -> [Report; 2] {
    [pressed(usage), Report::released(ReportId::Consumer)]
}

fn all(parts: &[&[Report]]) -> Vec<Report> {
    parts.concat()
}

#[test]
fn a_detent_reaches_the_host_as_one_stroke() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    assert_eq!(bench.sent, RELEASES);

    bench.detent(Turn::Clockwise)?;
    assert_eq!(
        bench.sent,
        all(&[&RELEASES, &stroke(ConsumerUsage::VOLUME_INCREMENT)])
    );
    bench.detent(Turn::Counterclockwise)?;
    bench.detent(Turn::Counterclockwise)?;
    assert_eq!(
        bench.sent,
        all(&[
            &RELEASES,
            &stroke(ConsumerUsage::VOLUME_INCREMENT),
            &stroke(ConsumerUsage::VOLUME_DECREMENT),
            &stroke(ConsumerUsage::VOLUME_DECREMENT),
        ])
    );
    Ok(())
}

#[test]
fn a_detent_queued_during_a_stall_steps_once() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;

    bench.detent_during_a_stall(Turn::Clockwise)?;
    assert_eq!(bench.sent, RELEASES, "no task ran during the stall");
    bench.settle()?;
    assert_eq!(
        bench.sent,
        all(&[&RELEASES, &stroke(ConsumerUsage::VOLUME_INCREMENT)])
    );
    bench.advance_us(1_000_000)?;
    assert_eq!(bench.sent.len(), RELEASES.len() + 2);
    Ok(())
}

#[test]
fn a_detent_without_a_link_sends_nothing() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.detent(Turn::Clockwise)?;
    bench.advance_us(1_000_000)?;
    assert_eq!(bench.sent, []);

    bench.link(true)?;
    bench.advance_us(1_000_000)?;
    assert_eq!(
        bench.sent, RELEASES,
        "a stroke from before the link arrived"
    );
    Ok(())
}

#[test]
fn a_report_waits_for_the_acknowledgement_of_the_one_before() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.prompt = false;
    bench.link(true)?;
    for answered in 0..RELEASES.len() {
        bench.advance_us(50_000)?;
        assert_eq!(bench.sent, RELEASES[..=answered]);
        bench.answer(Ok(()))?;
    }
    bench.detent(Turn::Clockwise)?;
    bench.advance_us(50_000)?;
    assert_eq!(
        bench.sent,
        all(&[&RELEASES, &[pressed(ConsumerUsage::VOLUME_INCREMENT)]]),
        "the release left before the host took the press"
    );
    bench.answer(Ok(()))?;
    assert_eq!(
        bench.sent,
        all(&[&RELEASES, &stroke(ConsumerUsage::VOLUME_INCREMENT)])
    );
    Ok(())
}

#[test]
fn a_link_lost_with_a_report_in_flight_releases_first_on_the_next_link() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    bench.prompt = false;
    bench.detent(Turn::Clockwise)?;
    let before_the_loss = all(&[&RELEASES, &[pressed(ConsumerUsage::VOLUME_INCREMENT)]]);
    assert_eq!(bench.sent, before_the_loss);

    bench.answer(Err(LinkLost))?;
    bench.link(false)?;
    bench.advance_us(1_000_000)?;
    assert_eq!(bench.sent, before_the_loss, "a report left without a link");

    bench.prompt = true;
    bench.link(true)?;
    bench.advance_us(1_000_000)?;
    assert_eq!(
        bench.sent,
        all(&[&before_the_loss, &RELEASES]),
        "the next link has to start with the releases and nothing else"
    );
    bench.detent(Turn::Clockwise)?;
    assert_eq!(
        bench.sent,
        all(&[
            &before_the_loss,
            &RELEASES,
            &stroke(ConsumerUsage::VOLUME_INCREMENT)
        ])
    );
    Ok(())
}

#[test]
fn a_report_from_before_a_link_loss_never_reaches_the_next_link() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;

    bench.detent_during_a_stall(Turn::Clockwise)?;
    bench.queue_link(false)?;
    bench.queue_link(true)?;
    bench.settle()?;
    bench.advance_us(1_000_000)?;
    assert_eq!(
        bench.sent,
        all(&[&RELEASES, &RELEASES]),
        "the press from before the loss reached the next link"
    );
    Ok(())
}

#[test]
fn a_side_key_changes_the_layer_that_the_knob_turns() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    bench.press(Key::Boot)?;
    bench.detent(Turn::Clockwise)?;
    let scroll = Report::Pointer(PointerReport {
        wheel: Axis::clamped(-1),
        ..PointerReport::RELEASED
    });
    let scrolled = all(&[&RELEASES, &[scroll, Report::released(ReportId::Pointer)]]);
    assert_eq!(bench.sent, scrolled);

    bench.press(Key::Power)?;
    bench.detent(Turn::Clockwise)?;
    assert_eq!(
        bench.sent,
        all(&[&scrolled, &stroke(ConsumerUsage::VOLUME_INCREMENT)])
    );
    Ok(())
}

#[test]
fn a_temporary_layer_returns_home_on_ticks_alone() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &BRIEF));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    bench.press(Key::Boot)?;
    bench.detent(Turn::Clockwise)?;
    let brief = all(&[&RELEASES, &stroke(ConsumerUsage::SCAN_NEXT_TRACK)]);
    assert_eq!(bench.sent, brief);

    let quiet = u64::from(TUNING.layer_return_us);
    bench.advance_us(quiet - 1_000_000)?;
    bench.detent(Turn::Clockwise)?;
    let still_brief = all(&[&brief, &stroke(ConsumerUsage::SCAN_NEXT_TRACK)]);
    assert_eq!(bench.sent, still_brief, "the layer returned too early");

    bench.advance_us(quiet + 100_000)?;
    bench.detent(Turn::Clockwise)?;
    assert_eq!(
        bench.sent,
        all(&[&still_brief, &stroke(ConsumerUsage::VOLUME_INCREMENT)])
    );
    Ok(())
}

#[test]
fn a_tap_on_the_panel_reaches_the_host_as_its_binding() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &GESTURES));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    bench.advance_us(CONTROLLER_START_US)?;
    assert_eq!(rig.controller.resets(), 1);

    bench.rest(CENTER, 60_000)?;
    assert_eq!(
        bench.sent, RELEASES,
        "a tap completed before the finger lifted"
    );
    bench.lift()?;
    let tapped = all(&[&RELEASES, &stroke(ConsumerUsage::MUTE)]);
    assert_eq!(bench.sent, tapped);
    bench.advance_us(1_000_000)?;
    assert_eq!(bench.sent, tapped);

    bench.rest(Point { x: 120, y: 330 }, 700_000)?;
    bench.lift()?;
    assert_eq!(
        bench.sent,
        all(&[&tapped, &stroke(ConsumerUsage::PLAY_PAUSE)]),
        "a long rest has to run its own binding and no tap"
    );
    assert_eq!(rig.controller.resets(), 1);
    Ok(())
}

#[test]
fn a_resting_finger_selects_the_held_knob_binding() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &GESTURES));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    bench.advance_us(CONTROLLER_START_US)?;

    bench.rest(CENTER, 60_000)?;
    bench.detent(Turn::Clockwise)?;
    let held = all(&[&RELEASES, &stroke(ConsumerUsage::SCAN_NEXT_TRACK)]);
    assert_eq!(bench.sent, held);
    bench.lift()?;
    bench.advance_us(1_000_000)?;
    assert_eq!(
        bench.sent, held,
        "a finger that held a step completed a gesture"
    );

    bench.detent(Turn::Clockwise)?;
    assert_eq!(
        bench.sent,
        all(&[&held, &stroke(ConsumerUsage::VOLUME_INCREMENT)])
    );
    Ok(())
}

#[test]
fn a_swipe_toward_the_left_edge_enters_the_next_layer() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &GESTURES));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    bench.advance_us(CONTROLLER_START_US)?;
    let (right, left) = (Point { x: 333, y: 233 }, Point { x: 133, y: 233 });

    bench.swipe(right, left, 100_000)?;
    bench.detent(Turn::Clockwise)?;
    let other = all(&[&RELEASES, &stroke(ConsumerUsage::SCAN_PREVIOUS_TRACK)]);
    assert_eq!(bench.sent, other, "the layer follows the mirrored axis");

    bench.swipe(left, right, 100_000)?;
    bench.detent(Turn::Clockwise)?;
    assert_eq!(
        bench.sent,
        all(&[&other, &stroke(ConsumerUsage::VOLUME_INCREMENT)])
    );
    Ok(())
}

#[test]
fn a_faulted_report_at_the_lift_still_lifts_the_finger() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &GESTURES));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    bench.advance_us(CONTROLLER_START_US)?;

    bench.rest(CENTER, 60_000)?;
    rig.controller.garble(1);
    bench.lift()?;
    bench.advance_us(50_000)?;
    let tapped = all(&[&RELEASES, &stroke(ConsumerUsage::MUTE)]);
    assert_eq!(
        bench.sent, tapped,
        "one unreadable report kept the finger down"
    );
    bench.advance_us(1_000_000)?;
    assert_eq!(bench.sent, tapped);
    Ok(())
}

#[test]
fn a_controller_fault_never_lifts_the_finger() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &GESTURES));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    bench.advance_us(CONTROLLER_START_US)?;

    bench.rest(CENTER, 60_000)?;
    rig.controller.garble(3);
    bench.advance_us(60_000)?;
    assert_eq!(bench.sent, RELEASES, "an unreadable report completed a tap");
    bench.detent(Turn::Clockwise)?;
    assert_eq!(
        bench.sent,
        all(&[&RELEASES, &stroke(ConsumerUsage::SCAN_NEXT_TRACK)]),
        "an unreadable report dropped the resting finger"
    );
    assert_eq!(
        rig.controller.resets(),
        1,
        "three unreadable reports restarted the controller"
    );
    Ok(())
}

#[test]
fn a_silent_controller_cancels_the_contact_and_starts_again() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &GESTURES));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    bench.advance_us(CONTROLLER_START_US)?;

    bench.rest(CENTER, 100_000)?;
    rig.controller.silence(true);
    bench.advance_us(200_000)?;
    bench.finger(None);
    bench.detent(Turn::Clockwise)?;
    let plain = all(&[&RELEASES, &stroke(ConsumerUsage::VOLUME_INCREMENT)]);
    assert_eq!(
        bench.sent, plain,
        "a contact that the controller lost still held the knob"
    );
    bench.advance_us(2_000_000)?;
    assert_eq!(bench.sent, plain, "a lost contact completed a gesture");

    rig.controller.silence(false);
    bench.advance_us(2_000_000)?;
    assert!(rig.controller.resets() >= 2, "{}", rig.controller.resets());
    bench.rest(CENTER, 60_000)?;
    bench.lift()?;
    assert_eq!(bench.sent, all(&[&plain, &stroke(ConsumerUsage::MUTE)]));
    Ok(())
}

#[test]
fn a_position_past_the_panel_reaches_no_binding() -> io::Result<()> {
    let rig = Rig::new();
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &GESTURES));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    bench.advance_us(CONTROLLER_START_US)?;

    rig.controller.place(Some((466, 233)));
    bench.advance_us(700_000)?;
    rig.controller.place(None);
    bench.advance_us(1_000_000)?;
    assert_eq!(bench.sent, RELEASES);

    rig.controller.place(Some((4095, 4095)));
    bench.advance_us(100_000)?;
    bench.detent(Turn::Clockwise)?;
    assert_eq!(
        bench.sent,
        all(&[&RELEASES, &stroke(ConsumerUsage::VOLUME_INCREMENT)]),
        "a position past the panel held the knob"
    );
    Ok(())
}

#[test]
fn the_knob_reaches_the_host_without_a_controller() -> io::Result<()> {
    let rig = Rig::new();
    rig.controller.silence(true);
    let (board, wires) = fakes(&rig);
    let root = pin!(run(board, &GESTURES));
    let mut bench = Bench::new(root, &rig, wires)?;
    bench.link(true)?;
    bench.advance_us(3_000_000)?;
    bench.detent(Turn::Clockwise)?;
    assert_eq!(
        bench.sent,
        all(&[&RELEASES, &stroke(ConsumerUsage::VOLUME_INCREMENT)])
    );
    assert!(
        rig.controller.resets() >= 2,
        "the task gave up on a silent controller"
    );
    Ok(())
}

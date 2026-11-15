use crate::support::{Bench, Clock, Key, Turn, fakes};
use device_core::{
    binding::{Action, Layer, LayerChange, Name, Profile, Trigger},
    hid::{Axis, ConsumerReport, ConsumerUsage, PointerReport, Report, ReportId},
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
    let clock = Clock::new();
    let (board, wires) = fakes(&clock);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &clock, wires)?;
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
    let clock = Clock::new();
    let (board, wires) = fakes(&clock);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &clock, wires)?;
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
    let clock = Clock::new();
    let (board, wires) = fakes(&clock);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &clock, wires)?;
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
    let clock = Clock::new();
    let (board, wires) = fakes(&clock);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &clock, wires)?;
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
    let clock = Clock::new();
    let (board, wires) = fakes(&clock);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &clock, wires)?;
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
    let clock = Clock::new();
    let (board, wires) = fakes(&clock);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &clock, wires)?;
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
    let clock = Clock::new();
    let (board, wires) = fakes(&clock);
    let root = pin!(run(board, &DESK));
    let mut bench = Bench::new(root, &clock, wires)?;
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
    let clock = Clock::new();
    let (board, wires) = fakes(&clock);
    let root = pin!(run(board, &BRIEF));
    let mut bench = Bench::new(root, &clock, wires)?;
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

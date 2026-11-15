use device_core::{
    hid::{
        Axis, ConsumerReport, ConsumerUsage, KeyCode, KeyboardReport, Modifiers, PointerReport,
        Report, ReportId,
    },
    pump::ReportPump,
};

const LONGEST_RUN: u8 = 4;
const VOLUME_UP: Report =
    Report::Consumer(ConsumerReport::pressed(ConsumerUsage::VOLUME_INCREMENT));
const VOLUME_DOWN: Report =
    Report::Consumer(ConsumerReport::pressed(ConsumerUsage::VOLUME_DECREMENT));
const MUTE: Report = Report::Consumer(ConsumerReport::pressed(ConsumerUsage::MUTE));
const CONSUMER_RELEASE: Report = Report::released(ReportId::Consumer);
const KEYBOARD_RELEASE: Report = Report::released(ReportId::Keyboard);
const POINTER_RELEASE: Report = Report::released(ReportId::Pointer);

fn undo() -> Report {
    Report::Keyboard(
        KeyboardReport::chord(Modifiers::LEFT_GUI, &[KeyCode::Z])
            .unwrap_or(KeyboardReport::RELEASED),
    )
}

fn scroll(lines: i32) -> Report {
    Report::Pointer(PointerReport {
        wheel: Axis::clamped(lines),
        ..PointerReport::RELEASED
    })
}

fn pump() -> ReportPump {
    ReportPump::new(LONGEST_RUN)
}

/// Takes reports until the pump has none, with a bound that a faulty pump can't exceed.
fn drain(mut pump: ReportPump) -> (ReportPump, Vec<Report>) {
    let mut sent = Vec::new();
    for _ in 0..1_000 {
        let (next, report) = pump.next();
        pump = next;
        match report {
            Some(report) => sent.push(report),
            None => break,
        }
    }
    (pump, sent)
}

#[test]
fn an_idle_pump_has_nothing_to_send() {
    let pump = pump();
    assert!(pump.is_idle());
    assert_eq!(pump.next(), (pump, None));
    assert_eq!(pump.dropped(), 0);
}

#[test]
fn a_stroke_goes_out_as_a_press_and_its_release() {
    let pump = pump().stroke(VOLUME_UP);
    assert!(!pump.is_idle());
    let (pump, first) = pump.next();
    assert_eq!(first, Some(VOLUME_UP));
    assert!(!pump.is_idle());
    let (pump, second) = pump.next();
    assert_eq!(second, Some(CONSUMER_RELEASE));
    assert!(pump.is_idle());
    assert_eq!(pump.next().1, None);
}

#[test]
fn strokes_keep_their_order_across_report_kinds() {
    let pump = pump().stroke(VOLUME_UP).stroke(undo()).stroke(scroll(-3));
    let (pump, sent) = drain(pump);
    assert_eq!(
        sent,
        [
            VOLUME_UP,
            CONSUMER_RELEASE,
            undo(),
            KEYBOARD_RELEASE,
            scroll(-3),
            POINTER_RELEASE
        ]
    );
    assert!(pump.is_idle());
}

#[test]
fn equal_strokes_each_keep_their_own_press_and_release() {
    let pump = pump().stroke(VOLUME_UP).stroke(VOLUME_UP).stroke(VOLUME_UP);
    let (pump, sent) = drain(pump);
    assert_eq!(
        sent,
        [
            VOLUME_UP,
            CONSUMER_RELEASE,
            VOLUME_UP,
            CONSUMER_RELEASE,
            VOLUME_UP,
            CONSUMER_RELEASE
        ]
    );
    assert_eq!(pump.dropped(), 0);
}

#[test]
fn a_run_of_equal_strokes_stops_at_its_limit() {
    let mut pump = pump();
    for _ in 0..usize::from(LONGEST_RUN) + 3 {
        pump = pump.stroke(VOLUME_UP);
    }
    assert_eq!(pump.dropped(), 3);
    let (pump, sent) = drain(pump);
    assert_eq!(sent.len(), usize::from(LONGEST_RUN) * 2);
    assert!(pump.is_idle());
    assert_eq!(pump.dropped(), 3);
}

#[test]
fn a_run_takes_one_slot_and_a_new_run_starts_after_another_stroke() {
    let mut pump = pump();
    for stroke in [VOLUME_UP, VOLUME_UP, VOLUME_DOWN, VOLUME_UP] {
        pump = pump.stroke(stroke);
    }
    let (_, sent) = drain(pump);
    let presses: Vec<Report> = sent
        .into_iter()
        .filter(|report| !report.is_released())
        .collect();
    assert_eq!(presses, [VOLUME_UP, VOLUME_UP, VOLUME_DOWN, VOLUME_UP]);
}

#[test]
fn a_full_queue_drops_the_newest_stroke() {
    let mut pump = pump();
    let cycle = [VOLUME_UP, VOLUME_DOWN, MUTE];
    for index in 0..ReportPump::SLOTS + 2 {
        pump = pump.stroke(cycle[index % cycle.len()]);
    }
    assert_eq!(pump.dropped(), 2);
    let (pump, sent) = drain(pump);
    assert_eq!(sent.len(), ReportPump::SLOTS * 2);
    assert_eq!(sent.first(), Some(&VOLUME_UP));
    assert_eq!(sent.get(sent.len() - 2), Some(&VOLUME_DOWN));
    assert!(pump.is_idle());
}

#[test]
fn a_stroke_that_equals_the_last_waiting_run_joins_a_full_queue() {
    let mut pump = pump();
    let cycle = [VOLUME_UP, VOLUME_DOWN];
    for index in 0..ReportPump::SLOTS {
        pump = pump.stroke(cycle[index % cycle.len()]);
    }
    let pump = pump.stroke(VOLUME_UP).stroke(VOLUME_DOWN);
    assert_eq!(pump.dropped(), 1);
    let (_, sent) = drain(pump);
    assert_eq!(sent.len(), (ReportPump::SLOTS + 1) * 2);
}

#[test]
fn room_returns_as_the_link_takes_reports() {
    let mut pump = pump();
    for _ in 0..LONGEST_RUN {
        pump = pump.stroke(MUTE);
    }
    let (next, first) = pump.next();
    assert_eq!(first, Some(MUTE));
    let pump = next.stroke(MUTE);
    assert_eq!(pump.dropped(), 0);
    let (_, sent) = drain(pump);
    assert_eq!(sent.first(), Some(&CONSUMER_RELEASE));
    assert_eq!(sent.len(), 1 + usize::from(LONGEST_RUN) * 2);
}

#[test]
fn a_release_report_is_no_stroke() {
    let pump = pump()
        .stroke(CONSUMER_RELEASE)
        .stroke(KEYBOARD_RELEASE)
        .stroke(POINTER_RELEASE);
    assert!(pump.is_idle());
    assert_eq!(pump.dropped(), 0);
    assert_eq!(pump.next().1, None);
}

#[test]
fn a_reset_forgets_waiting_strokes_and_the_owed_release() {
    let pump = pump().stroke(VOLUME_UP).stroke(undo());
    let (pump, first) = pump.next();
    assert_eq!(first, Some(VOLUME_UP));
    let pump = pump.reset();
    assert!(pump.is_idle());
    assert_eq!(pump.next().1, None);
    let (_, sent) = drain(pump.stroke(MUTE));
    assert_eq!(sent, [MUTE, CONSUMER_RELEASE]);
}

#[test]
fn owing_every_release_sends_each_identifier_before_any_stroke() {
    let pump = pump().stroke(VOLUME_UP).release_all();
    assert!(!pump.is_idle());
    let (pump, sent) = drain(pump);
    assert_eq!(
        sent,
        [
            KEYBOARD_RELEASE,
            CONSUMER_RELEASE,
            POINTER_RELEASE,
            VOLUME_UP,
            CONSUMER_RELEASE
        ]
    );
    assert!(pump.is_idle());
}

#[test]
fn owing_every_release_twice_sends_each_identifier_once() {
    let (pump, sent) = drain(pump().release_all().release_all());
    assert_eq!(sent, [KEYBOARD_RELEASE, CONSUMER_RELEASE, POINTER_RELEASE]);
    assert!(pump.is_idle());
}

#[test]
fn a_press_before_every_release_is_owed_keeps_one_release_of_its_identifier() {
    let (pump, press) = pump().stroke(scroll(2)).next();
    assert_eq!(press, Some(scroll(2)));
    let (_, sent) = drain(pump.release_all());
    assert_eq!(sent, [KEYBOARD_RELEASE, CONSUMER_RELEASE, POINTER_RELEASE]);
}

#[test]
fn a_reset_forgets_every_owed_release() {
    let (pump, first) = pump().release_all().next();
    assert_eq!(first, Some(KEYBOARD_RELEASE));
    let pump = pump.reset();
    assert!(pump.is_idle());
    assert_eq!(pump.next().1, None);
}

#[test]
fn every_press_is_followed_at_once_by_the_release_of_its_identifier() {
    let strokes = [VOLUME_UP, VOLUME_DOWN, MUTE, undo(), scroll(1), scroll(-1)];
    let mut state = 0x2545_F491_u32;
    let mut pump = pump();
    let mut sent = Vec::new();
    for _ in 0..5_000 {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let choice = usize::try_from(state >> 24).unwrap_or(0);
        if choice % 3 == 0 {
            let (next, report) = pump.next();
            pump = next;
            sent.extend(report);
        } else {
            pump = pump.stroke(strokes[choice % strokes.len()]);
        }
    }
    let (pump, rest) = drain(pump);
    sent.extend(rest);
    assert!(pump.is_idle());
    assert!(sent.len() > 1_000);
    assert_eq!(sent.len() % 2, 0);
    for pair in sent.chunks(2) {
        let (press, release) = (pair[0], pair[1]);
        assert!(!press.is_released());
        assert_eq!(release, Report::released(press.id()));
    }
}

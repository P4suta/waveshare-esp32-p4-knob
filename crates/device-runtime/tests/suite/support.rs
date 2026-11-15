use core::convert::Infallible;
use device_core::{
    hid::Report,
    input::{contact::Point, keys::KeySample, knob::KnobSample},
    layout::PANEL,
    time::Micros,
};
use device_runtime::{
    board::{Board, Ports},
    ports::{ControllerFault, ControllerIo, HidIo, KeysIo, KnobIo, LinkLost, Timebase},
};
use p4knob_bsp::timing::{CONTROLLER_PERIOD_US, KEY_SAMPLE_US, KNOB_SAMPLE_US, TUNING};
use std::{
    cell::Cell,
    future::{Future, poll_fn},
    io,
    marker::PhantomData,
    pin::Pin,
    sync::mpsc::{Receiver, Sender, channel},
    task::{Context, Poll, Waker},
};

/// The most polls that one settling takes before the bench calls the tasks stuck.
const POLL_LIMIT: usize = 10_000;
/// How long a knob switch stays closed in one detent, which is the shortest closure that the publisher measured.
const DETENT_CLOSED_US: u64 = 5_000;
/// How long the bench samples an open switch after a detent, which exceeds the hold of the decoder.
const DETENT_OPEN_US: u64 = 3_000;
/// How long the bench rests after a detent, so two detents keep the publisher's shortest spacing.
const DETENT_REST_US: u64 = 10_000;
/// How long a finger holds a side key.
const KEY_HELD_US: u64 = 60_000;

/// The clock of one bench, in microseconds.
pub struct Clock(Cell<u64>);

impl Clock {
    pub const fn new() -> Self {
        Self(Cell::new(0))
    }

    fn now(&self) -> Micros {
        Micros(self.0.get())
    }
}

/// The last pixel of the panel on each axis.
const LAST: u16 = PANEL.diameter - 1;
const REPORT_REGISTER: [u8; 2] = [0xD0, 0x00];
const CHECK_CODE_REGISTER: [u8; 2] = [0xD1, 0xFC];
const RESOLUTION_REGISTER: [u8; 2] = [0xD1, 0xF8];
const PROJECT_REGISTER: [u8; 2] = [0xD2, 0x04];
const REPORT_BYTES: usize = 10;
const ANSWER_BYTES: usize = 4;

/// The capacitive controller as its port sees it, with the finger that the bench moves.
pub struct Controller {
    /// The finger position in the controller's own axes.
    finger: Cell<Option<(u16, u16)>>,
    silent: Cell<bool>,
    garbled: Cell<u32>,
    held_in_reset: Cell<bool>,
    resets: Cell<u32>,
    selected: Cell<[u8; 2]>,
}

impl Controller {
    const fn new() -> Self {
        Self {
            finger: Cell::new(None),
            silent: Cell::new(false),
            garbled: Cell::new(0),
            held_in_reset: Cell::new(false),
            resets: Cell::new(0),
            selected: Cell::new([0; 2]),
        }
    }

    /// Makes the controller take no transfer, or lets it answer again.
    pub fn silence(&self, silent: bool) {
        self.silent.set(silent);
    }

    /// Gives the next reports a wrong acknowledge byte.
    pub fn garble(&self, reports: u32) {
        self.garbled.set(reports);
    }

    /// How often the reset line held the controller and let it run again.
    pub fn resets(&self) -> u32 {
        self.resets.get()
    }

    /// Puts a finger at a position in the controller's own axes, or lifts it.
    pub fn place(&self, position: Option<(u16, u16)>) {
        self.finger.set(position);
    }

    /// The report that the controller gives for its finger.
    pub fn report(&self) -> [u8; REPORT_BYTES] {
        let mut report = [0; REPORT_BYTES];
        let garbled = self.garbled.get();
        report[6] = if garbled > 0 { 0x00 } else { 0xAB };
        self.garbled.set(garbled.saturating_sub(1));
        if let Some((x, y)) = self.finger.get() {
            let [x_high, x_low] = (x << 4).to_be_bytes();
            let [y_high, y_low] = (y << 4).to_be_bytes();
            report[0] = 0x06;
            report[1] = x_high;
            report[2] = y_high;
            report[3] = x_low | (y_low >> 4);
            report[5] = 1;
        }
        report
    }
}

pub struct FakeController<'a>(&'a Controller);

impl ControllerIo for FakeController<'_> {
    fn reset(&mut self, asserted: bool) -> Result<(), ControllerFault> {
        if self.0.held_in_reset.replace(asserted) && !asserted {
            self.0.resets.set(self.0.resets.get() + 1);
        }
        Ok(())
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), ControllerFault> {
        if self.0.silent.get() || self.0.held_in_reset.get() {
            return Err(ControllerFault);
        }
        let selected = bytes.try_into().map_err(|_| ControllerFault)?;
        self.0.selected.set(selected);
        Ok(())
    }

    fn read(&mut self, bytes: &mut [u8]) -> Result<(), ControllerFault> {
        if self.0.silent.get() || self.0.held_in_reset.get() {
            return Err(ControllerFault);
        }
        let side = PANEL.diameter.to_le_bytes();
        match (self.0.selected.get(), bytes.len()) {
            (REPORT_REGISTER, REPORT_BYTES) => bytes.copy_from_slice(&self.0.report()),
            (RESOLUTION_REGISTER, ANSWER_BYTES) => {
                bytes.copy_from_slice(&[side[0], side[1], side[0], side[1]]);
            }
            (CHECK_CODE_REGISTER | PROJECT_REGISTER, ANSWER_BYTES) => bytes.fill(0),
            _ => return Err(ControllerFault),
        }
        Ok(())
    }
}

/// Everything that outlives the tasks of one bench.
pub struct Rig {
    clock: Clock,
    pub controller: Controller,
}

impl Rig {
    pub const fn new() -> Self {
        Self {
            clock: Clock::new(),
            controller: Controller::new(),
        }
    }
}

/// Takes the oldest entry of a queue once the bench has put one there.
///
/// The bench polls the tasks after each change, so the future registers no waker.
fn oldest<T>(queue: &Receiver<T>) -> impl Future<Output = T> + '_ {
    poll_fn(move |_| queue.try_recv().map_or(Poll::Pending, Poll::Ready))
}

pub struct FakeTime<'a>(&'a Clock);

impl Timebase for FakeTime<'_> {
    fn now(&self) -> Micros {
        self.0.now()
    }

    fn wait_until(&self, at: Micros) -> impl Future<Output = ()> {
        let clock = self.0;
        poll_fn(move |_| {
            if clock.now() >= at {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
    }
}

pub struct FakeKnob {
    samples: Receiver<KnobSample>,
}

impl KnobIo for FakeKnob {
    fn next(&mut self) -> impl Future<Output = KnobSample> {
        oldest(&self.samples)
    }
}

pub struct FakeKeys {
    samples: Receiver<KeySample>,
}

impl KeysIo for FakeKeys {
    fn next(&mut self) -> impl Future<Output = KeySample> {
        oldest(&self.samples)
    }
}

/// A link that takes each report at once and answers it when the bench says so.
pub struct FakeHid {
    changes: Receiver<bool>,
    taken: Sender<Report>,
    answers: Receiver<Result<(), LinkLost>>,
}

impl HidIo for FakeHid {
    fn changed(&mut self) -> impl Future<Output = bool> {
        oldest(&self.changes)
    }

    async fn send(&mut self, report: Report) -> Result<(), LinkLost> {
        if self.taken.send(report).is_err() {
            return Err(LinkLost);
        }
        oldest(&self.answers).await
    }
}

pub struct Fakes<'a>(PhantomData<&'a Rig>);

impl<'a> Ports for Fakes<'a> {
    type Time = FakeTime<'a>;
    type Knob = FakeKnob;
    type Keys = FakeKeys;
    type Controller = FakeController<'a>;
    type Hid = FakeHid;
}

/// The bench side of every fake.
pub struct Wires {
    knob: Sender<KnobSample>,
    keys: Sender<KeySample>,
    link: Sender<bool>,
    taken: Receiver<Report>,
    answers: Sender<Result<(), LinkLost>>,
}

/// Builds a board of fakes on the given rig with the wires that drive it.
pub fn fakes(rig: &Rig) -> (Board<Fakes<'_>>, Wires) {
    let (knob, knob_samples) = channel();
    let (keys, key_samples) = channel();
    let (link, changes) = channel();
    let (taken_reports, taken) = channel();
    let (answers, link_answers) = channel();
    (
        Board {
            time: FakeTime(&rig.clock),
            knob: FakeKnob {
                samples: knob_samples,
            },
            keys: FakeKeys {
                samples: key_samples,
            },
            controller: FakeController(&rig.controller),
            hid: FakeHid {
                changes,
                taken: taken_reports,
                answers: link_answers,
            },
        },
        Wires {
            knob,
            keys,
            link,
            taken,
            answers,
        },
    )
}

#[expect(
    clippy::disallowed_types,
    reason = "A waker owns its flag through shared ownership, and the bench reads the same flag."
)]
mod wake {
    use std::{
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        task::{Wake, Waker},
    };

    struct Flag(AtomicBool);

    impl Wake for Flag {
        fn wake(self: Arc<Self>) {
            self.0.store(true, Ordering::Release);
        }
    }

    /// Tells whether a task asked for another poll.
    pub struct Woken(Arc<Flag>);

    impl Woken {
        pub fn new() -> (Self, Waker) {
            let flag = Arc::new(Flag(AtomicBool::new(false)));
            (Self(flag.clone()), Waker::from(flag))
        }

        /// Reads and clears the request.
        pub fn take(&self) -> bool {
            self.0.0.swap(false, Ordering::AcqRel)
        }
    }
}

/// One side of the knob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Clockwise,
    Counterclockwise,
}

/// One side key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Boot,
    Power,
}

fn stuck(reason: &str) -> io::Error {
    io::Error::other(reason.to_owned())
}

/// Runs the tasks on a board of fakes and plays the person and the host.
pub struct Bench<'a> {
    root: Pin<&'a mut dyn Future<Output = Infallible>>,
    rig: &'a Rig,
    wires: Wires,
    woken: wake::Woken,
    waker: Waker,
    /// Every report that the link took, in order.
    pub sent: Vec<Report>,
    /// Whether the host takes each report as soon as the link has it.
    pub prompt: bool,
}

impl<'a> Bench<'a> {
    /// Starts the tasks with a host that takes each report at once.
    ///
    /// # Errors
    ///
    /// Returns an error when the tasks never go quiet.
    pub fn new(
        root: Pin<&'a mut dyn Future<Output = Infallible>>,
        rig: &'a Rig,
        wires: Wires,
    ) -> io::Result<Self> {
        let (woken, waker) = wake::Woken::new();
        let mut bench = Self {
            root,
            rig,
            wires,
            woken,
            waker,
            sent: Vec::new(),
            prompt: true,
        };
        bench.knob(None)?;
        bench.keys(None)?;
        Ok(bench)
    }

    /// Polls the tasks until none asks for another poll and the link took no further report.
    ///
    /// # Errors
    ///
    /// Returns an error when the tasks never go quiet.
    pub fn settle(&mut self) -> io::Result<()> {
        for _ in 0..POLL_LIMIT {
            let mut context = Context::from_waker(&self.waker);
            match self.root.as_mut().poll(&mut context) {
                Poll::Pending => {}
                Poll::Ready(never) => match never {},
            }
            let mut answered = false;
            while let Ok(report) = self.wires.taken.try_recv() {
                self.sent.push(report);
                if self.prompt {
                    self.wires
                        .answers
                        .send(Ok(()))
                        .map_err(|_| stuck("the link is gone"))?;
                    answered = true;
                }
            }
            if !self.woken.take() && !answered {
                return Ok(());
            }
        }
        Err(stuck("the tasks never went quiet"))
    }

    /// Lets time pass in steps of one knob sample period.
    ///
    /// # Errors
    ///
    /// Returns an error when the tasks never go quiet.
    pub fn advance_us(&mut self, duration_us: u64) -> io::Result<()> {
        let step = u64::from(KNOB_SAMPLE_US);
        let mut remaining = duration_us;
        while remaining > 0 {
            let passed = remaining.min(step);
            self.rig.clock.0.set(self.rig.clock.0.get() + passed);
            remaining -= passed;
            self.settle()?;
        }
        Ok(())
    }

    fn queue_knob(&self, closed: Option<Turn>) -> io::Result<()> {
        self.wires
            .knob
            .send(KnobSample {
                at: self.rig.clock.now(),
                clockwise_closed: closed == Some(Turn::Clockwise),
                counterclockwise_closed: closed == Some(Turn::Counterclockwise),
            })
            .map_err(|_| stuck("the knob port is gone"))
    }

    fn knob(&mut self, closed: Option<Turn>) -> io::Result<()> {
        self.queue_knob(closed)?;
        self.settle()
    }

    fn keys(&mut self, closed: Option<Key>) -> io::Result<()> {
        self.wires
            .keys
            .send(KeySample {
                at: self.rig.clock.now(),
                boot_closed: closed == Some(Key::Boot),
                power_closed: closed == Some(Key::Power),
            })
            .map_err(|_| stuck("the key port is gone"))?;
        self.settle()
    }

    /// Turns the knob by one detent while the tasks run.
    ///
    /// # Errors
    ///
    /// Returns an error when the tasks never go quiet.
    pub fn detent(&mut self, turn: Turn) -> io::Result<()> {
        let period = u64::from(KNOB_SAMPLE_US);
        for (closed, duration) in [(Some(turn), DETENT_CLOSED_US), (None, DETENT_OPEN_US)] {
            for _ in 0..duration / period {
                self.knob(closed)?;
                self.advance_us(period)?;
            }
        }
        self.knob(None)?;
        self.advance_us(DETENT_REST_US)
    }

    /// Turns the knob by one detent while no task runs, as during a stalled frame.
    ///
    /// The adapter keeps sampling, so every sample waits in its queue with its own time.
    ///
    /// # Errors
    ///
    /// Returns an error when the knob port is gone.
    pub fn detent_during_a_stall(&mut self, turn: Turn) -> io::Result<()> {
        let period = u64::from(KNOB_SAMPLE_US);
        for (closed, duration) in [(Some(turn), DETENT_CLOSED_US), (None, DETENT_OPEN_US)] {
            for _ in 0..duration / period {
                self.queue_knob(closed)?;
                self.rig.clock.0.set(self.rig.clock.0.get() + period);
            }
        }
        self.queue_knob(None)
    }

    /// Presses and releases one side key while the tasks run.
    ///
    /// # Errors
    ///
    /// Returns an error when the tasks never go quiet.
    pub fn press(&mut self, key: Key) -> io::Result<()> {
        let period = u64::from(KEY_SAMPLE_US);
        let settled = u64::from(TUNING.keys.hold_us) + period;
        for (closed, duration) in [(Some(key), KEY_HELD_US), (None, settled)] {
            for _ in 0..duration / period {
                self.keys(closed)?;
                self.advance_us(period)?;
            }
        }
        self.keys(None)
    }

    /// Changes the link without letting a task run.
    ///
    /// # Errors
    ///
    /// Returns an error when the link port is gone.
    pub fn queue_link(&self, up: bool) -> io::Result<()> {
        self.wires
            .link
            .send(up)
            .map_err(|_| stuck("the link port is gone"))
    }

    /// Changes the link while the tasks run.
    ///
    /// # Errors
    ///
    /// Returns an error when the tasks never go quiet.
    pub fn link(&mut self, up: bool) -> io::Result<()> {
        self.queue_link(up)?;
        self.settle()
    }

    /// Answers the report that the link took and the host hasn't answered.
    ///
    /// # Errors
    ///
    /// Returns an error when the tasks never go quiet.
    pub fn answer(&mut self, answer: Result<(), LinkLost>) -> io::Result<()> {
        self.wires
            .answers
            .send(answer)
            .map_err(|_| stuck("the link port is gone"))?;
        self.settle()
    }

    /// Puts a finger on a point of the panel, or lifts it.
    ///
    /// The controller counts both axes backward on this board, so its own position mirrors the panel point.
    pub fn finger(&self, point: Option<Point>) {
        self.rig
            .controller
            .place(point.map(|point| (LAST - point.x, LAST - point.y)));
    }

    /// Rests a finger on a point of the panel while the tasks run.
    ///
    /// # Errors
    ///
    /// Returns an error when the tasks never go quiet.
    pub fn rest(&mut self, point: Point, duration_us: u64) -> io::Result<()> {
        self.finger(Some(point));
        self.advance_us(duration_us)
    }

    /// Lifts the finger and lets the controller report the lift.
    ///
    /// # Errors
    ///
    /// Returns an error when the tasks never go quiet.
    pub fn lift(&mut self) -> io::Result<()> {
        self.finger(None);
        self.advance_us(2 * u64::from(CONTROLLER_PERIOD_US))
    }

    /// Moves a finger across the panel in a straight line while the tasks run, and lifts it.
    ///
    /// # Errors
    ///
    /// Returns an error when the tasks never go quiet.
    pub fn swipe(&mut self, from: Point, to: Point, duration_us: u64) -> io::Result<()> {
        let period = u64::from(CONTROLLER_PERIOD_US);
        let steps = i64::try_from((duration_us / period).max(1)).map_err(io::Error::other)?;
        for step in 0..=steps {
            let along = |start: u16, end: u16| {
                let travelled = (i64::from(end) - i64::from(start)) * step / steps;
                u16::try_from(i64::from(start) + travelled).unwrap_or(start)
            };
            self.rest(
                Point {
                    x: along(from.x, to.x),
                    y: along(from.y, to.y),
                },
                period,
            )?;
        }
        self.lift()
    }
}

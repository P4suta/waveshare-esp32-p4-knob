use crate::{
    capture::Input,
    pace::{RESTART_PAUSE_US, pause_ms},
    ports::{
        CaptureIo, ClockIo, ControllerFault, ControllerIo, MotionIo, PlaybackFault, PlaybackIo,
        PowerIo, Timebase,
    },
    state::{BusReport, System},
};
use core::convert::Infallible;
use cst9217::{
    ATTEMPTS, REPORT_BYTES, REPORT_EXCHANGE, RESET, Report, ResetStep, START, Step, report,
};
use device_core::{
    app::Event,
    diagnostics::{Answer, BusAnswers, ClockAnswer, CodecPath, MotionAnswer, PowerRegisters},
    input::{
        contact::{ContactSample, Point},
        motion::{Motion, MotionSample},
    },
    power::{Battery, Charge, StateOfCharge},
    time::Micros,
};
use embassy_futures::{
    select::{Either3, select3},
    yield_now,
};
use p4knob_bsp::{
    contact::point,
    timing::{CONTROLLER_PERIOD_US, MOTION, MOTION_PERIOD_US},
};
use pcf85063::{Kept, READ_BYTES, READ_START};

const SECOND_US: u64 = 1_000_000;

/// How often the bus task reads the power manager.
const POWER_PERIOD_US: u64 = 2_000_000;

/// How many steps of the playback codec the task walks before it lets the other tasks run.
const STEPS_PER_TURN: usize = 8;

/// Walks the steps of one sequence of the playback codec, and lets the other tasks run after each few of them.
///
/// An update reads its register and writes the read value with the bits of its mask replaced.
async fn walk(codec: &mut impl PlaybackIo, steps: &[es8389::Step]) -> Result<(), PlaybackFault> {
    for (index, step) in steps.iter().enumerate() {
        match *step {
            es8389::Step::Write { register, value } => codec.write(register, value)?,
            es8389::Step::Update {
                register,
                mask,
                value,
            } => {
                let read = codec.read(register)?;
                codec.write(register, es8389::updated(read, mask, value))?;
            }
            es8389::Step::Amplifier { on } => codec.amplify(on),
        }
        if (index + 1) % STEPS_PER_TURN == 0 {
            yield_now().await;
        }
    }
    Ok(())
}

/// Opens the playback codec, selects the format of the stream, and starts the output path.
async fn open(codec: &mut impl PlaybackIo) -> Result<(), PlaybackFault> {
    walk(codec, &es8389::OPEN).await?;
    walk(codec, &es8389::FORMAT).await?;
    walk(codec, &es8389::START).await
}

/// The output path of the playback codec as the task left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Output {
    /// The codec holds no step of this run, or it refused one.
    Closed,
    Stopped,
    Running,
}

impl Output {
    /// Brings the path to what a sound asks for and answers what the path is then.
    ///
    /// A closed codec walks its open, format, and start sequences, and a stopped one walks its start sequence.
    /// A refused step turns the amplifier off and closes the codec, so the next ask opens it again.
    async fn serve(&mut self, codec: &mut impl PlaybackIo, wanted: bool) -> CodecPath {
        let walked = match (wanted, *self) {
            (true, Self::Running) | (false, Self::Stopped | Self::Closed) => Ok(()),
            (true, Self::Stopped) => walk(codec, &es8389::START).await,
            (true, Self::Closed) => open(codec).await,
            (false, Self::Running) => walk(codec, &es8389::STOP).await,
        };
        match (walked, wanted, *self) {
            (Ok(()), true, _) => {
                *self = Self::Running;
                CodecPath::Running
            }
            (Ok(()), false, Self::Running) => {
                *self = Self::Stopped;
                CodecPath::Stopped
            }
            (Ok(()), false, Self::Stopped | Self::Closed) => CodecPath::Stopped,
            (Err(PlaybackFault), _, _) => {
                codec.amplify(false);
                *self = Self::Closed;
                CodecPath::Failed
            }
        }
    }

    /// Serves an ask of the audio task that waits, and answers it.
    async fn serve_waiting(&mut self, system: &System, codec: &mut impl PlaybackIo) {
        if let Some(wanted) = system.path_asks.try_take() {
            let path = self.serve(codec, wanted).await;
            system.path_answers.signal(path);
        }
    }
}

/// The other devices of the bus, which the task reads between two contact readings and after a restart pause.
struct Peers {
    /// The output path of the playback codec, which follows the asks of the audio task.
    output: Output,
    /// The input path of the input codec, which follows the asks of the audio task.
    input: Input,
    /// The instant of the next reading of the power manager.
    next_power: Micros,
    /// The motion sensor once its setup holds.
    motion: Option<Sensor>,
    report: BusReport,
    /// The report that the core task took last, or none before the first.
    passed: Option<BusReport>,
}

impl Peers {
    /// Waits until an instant and serves each ask of the audio task for either codec that arrives before it.
    async fn serve_until(
        &mut self,
        system: &System,
        time: &impl Timebase,
        bus: &mut (impl PlaybackIo + CaptureIo),
        until: Micros,
    ) {
        loop {
            match select3(
                time.wait_until(until),
                system.path_asks.wait(),
                system.input_asks.wait(),
            )
            .await
            {
                Either3::First(()) => return,
                Either3::Second(wanted) => {
                    let path = self.output.serve(bus, wanted).await;
                    system.path_answers.signal(path);
                }
                Either3::Third(wanted) => {
                    let path = self.input.serve(bus, wanted).await;
                    system.input_answers.signal(path);
                }
            }
        }
    }

    /// Reads each device whose period passed, and passes a changed report once in each power period.
    async fn poll(
        &mut self,
        system: &System,
        time: &impl Timebase,
        bus: &mut (impl PowerIo + MotionIo + PlaybackIo + CaptureIo),
    ) {
        self.output.serve_waiting(system, bus).await;
        self.input.serve_waiting(system, bus).await;
        if let Some(motion) = self.motion.as_mut() {
            motion
                .poll(system, time, bus, &mut self.report.answers.motion)
                .await;
        }
        let now = time.now();
        if now < self.next_power {
            return;
        }
        self.next_power = Micros(now.0.saturating_add(POWER_PERIOD_US));
        (self.report.battery, self.report.answers.power) = read_power(bus);
        if self.passed != Some(self.report) {
            self.passed = Some(self.report);
            system.reports.signal(self.report);
        }
    }
}

/// The detector of the motion sensor and the instant of its next reading.
struct Sensor {
    next: Micros,
    motion: Motion,
}

impl Sensor {
    /// Reads the identity and writes the setup of the publisher's example, and gives the readings that follow when both hold.
    ///
    /// Another identity or a refused transfer ends the setup, so the sensor gives no reading in this run.
    fn set_up(
        time: &impl Timebase,
        sensor: &mut impl MotionIo,
    ) -> (Option<Self>, Answer<MotionAnswer>) {
        let mut identity = [0];
        if sensor
            .read(qmi8658::IDENTITY_REGISTER, &mut identity)
            .is_err()
        {
            return (None, Answer::Silent);
        }
        let [identity] = identity;
        if identity != qmi8658::IDENTITY {
            return (None, Answer::Foreign(identity));
        }
        let set_up = qmi8658::SETUP
            .into_iter()
            .all(|write| sensor.write(write).is_ok());
        let answer = Answer::Read(MotionAnswer {
            identity,
            set_up,
            sample: None,
        });
        let sensor = set_up.then(|| Self {
            next: time.now(),
            motion: Motion::new(MOTION),
        });
        (sensor, answer)
    }

    /// Reads the sensor once its period passed, notes the sample in the answer, and passes a motion to the core.
    ///
    /// A refused reading leaves the detector as it is and states no answer.
    async fn poll(
        &mut self,
        system: &System,
        time: &impl Timebase,
        sensor: &mut impl MotionIo,
        answer: &mut Answer<MotionAnswer>,
    ) {
        let now = time.now();
        if now < self.next {
            return;
        }
        // The readings keep a grid of the period, so the length of a contact reading never stretches it.
        let period = u64::from(MOTION_PERIOD_US);
        let due = self.next.0.saturating_add(period);
        self.next = Micros(if due > now.0 {
            due
        } else {
            now.0.saturating_add(period)
        });
        let mut bytes = [0; qmi8658::SAMPLE_BYTES];
        if sensor.read(qmi8658::SAMPLE_START, &mut bytes).is_err() {
            *answer = Answer::Silent;
            return;
        }
        let qmi8658::Sample { x, y, z } = qmi8658::sample(bytes);
        *answer = Answer::Read(MotionAnswer {
            identity: qmi8658::IDENTITY,
            set_up: true,
            sample: Some([x, y, z]),
        });
        let (motion, moved) = self.motion.sample(MotionSample { at: now, x, y, z });
        self.motion = motion;
        if moved {
            system.events.send(Event::Motion(now)).await;
        }
    }
}

/// Reads the registers of the power manager, each in its own transfer, and states the battery with the answer of the chip.
///
/// A refused transfer or a reading of another chip states that the device read no battery.
fn read_power(power: &mut impl PowerIo) -> (Battery, Answer<PowerRegisters>) {
    let mut values = [0; axp2101::REGISTERS.len()];
    for (value, register) in values.iter_mut().zip(axp2101::REGISTERS) {
        let Ok(read) = power.read(register) else {
            return (Battery::Unread, Answer::Silent);
        };
        *value = read;
    }
    let [identity, status_1, status_2, percent] = values;
    let registers = Answer::Read(PowerRegisters {
        identity,
        status_1,
        status_2,
        percent,
    });
    match axp2101::read(values) {
        Ok(axp2101::Reading::Absent) => (Battery::Absent, registers),
        // The codec refuses a percentage past 100, so every reading names a state of charge.
        Ok(axp2101::Reading::Present { percent, charge }) => (
            StateOfCharge::new(percent).map_or(Battery::Unread, |level| Battery::Present {
                level,
                charge: match charge {
                    axp2101::Charge::Charging => Charge::Charging,
                    axp2101::Charge::Charged => Charge::Charged,
                    axp2101::Charge::Discharging => Charge::Discharging,
                    axp2101::Charge::Idle => Charge::Idle,
                },
            }),
            registers,
        ),
        Err(axp2101::PowerFault::Identity(identity)) => {
            (Battery::Unread, Answer::Foreign(identity))
        }
        Err(axp2101::PowerFault::Percent(_)) => (Battery::Unread, registers),
    }
}

/// Reads the real-time clock once, and a kept time sets the clock of the core with the instant of the read.
///
/// A refused transfer or a reading without a time leaves the clock of the core as it is.
async fn keep_time(
    system: &System,
    time: &impl Timebase,
    clock: &mut impl ClockIo,
) -> Answer<ClockAnswer> {
    let Some(registers) = read_clock(clock) else {
        return Answer::Silent;
    };
    if let Ok(kept) = pcf85063::read(&registers) {
        let at = time.now();
        system
            .events
            .send(Event::Time {
                seconds: kept.seconds,
                offset_minutes: kept.offset_minutes,
                at,
            })
            .await;
    }
    clock_answer(&registers)
}

/// Reads the registers from `Control_1` through the years register, or none from a clock that takes no transfer.
fn read_clock(clock: &mut impl ClockIo) -> Option<[u8; READ_BYTES]> {
    let mut registers = [0; READ_BYTES];
    (clock.write(&[READ_START]).is_ok() && clock.read(&mut registers).is_ok()).then_some(registers)
}

/// The oscillator flag and the free byte of a reading of the clock.
const fn clock_answer(registers: &[u8; READ_BYTES]) -> Answer<ClockAnswer> {
    Answer::Read(ClockAnswer {
        stopped: pcf85063::oscillator_stopped(registers),
        free_byte: pcf85063::free_byte(registers),
    })
}

/// Writes the host time that the clock is owed, moved on by the whole seconds since its arrival.
///
/// A refused write leaves without a retry, so a dead chip costs one transfer for each host time.
/// A written time reads the clock again, and the answer of that reading or of the refused write follows.
fn write_owed(
    system: &System,
    time: &impl Timebase,
    clock: &mut impl ClockIo,
) -> Option<Answer<ClockAnswer>> {
    let (kept, arrived) = system.clock_writes.try_take()?;
    let moved = Kept {
        seconds: kept.seconds + time.now().forward_since(arrived) / SECOND_US,
        ..kept
    };
    let bytes = pcf85063::write(moved).ok()?;
    if clock.write(&bytes).is_err() {
        return Some(Answer::Silent);
    }
    Some(read_clock(clock).map_or(Answer::Silent, |registers| clock_answer(&registers)))
}

/// The bytes of the three answers that the start sequence reads.
const START_ANSWER_BYTES: usize = 12;

/// What one reading says about the finger.
enum Reading {
    Rests(Point),
    Lifted,
    /// The controller gave no report that the task can read.
    Unreadable,
}

/// Walks the steps on the bus and fills the answers with the bytes of each read in order.
async fn exchange(
    controller: &mut impl ControllerIo,
    time: &impl Timebase,
    steps: &[Step],
    answers: &mut [u8],
) -> Result<(), ControllerFault> {
    let mut filled = 0;
    for step in steps {
        match *step {
            Step::Wait { ms } => pause_ms(time, ms).await,
            Step::Write(bytes) => controller.write(&bytes)?,
            Step::Read { length } => {
                let end = filled + usize::from(length);
                controller.read(answers.get_mut(filled..end).ok_or(ControllerFault)?)?;
                filled = end;
            }
        }
    }
    Ok(())
}

/// Resets the controller and puts it in the mode that the publisher's driver reads reports in.
async fn start(
    controller: &mut impl ControllerIo,
    time: &impl Timebase,
) -> Result<(), ControllerFault> {
    for step in RESET {
        match step {
            ResetStep::Line { asserted } => controller.reset(asserted)?,
            ResetStep::Wait { ms } => pause_ms(time, ms).await,
        }
    }
    exchange(controller, time, &START, &mut [0; START_ANSWER_BYTES]).await
}

async fn read(controller: &mut impl ControllerIo, time: &impl Timebase) -> Reading {
    let mut bytes = [0; REPORT_BYTES];
    if exchange(controller, time, &REPORT_EXCHANGE, &mut bytes)
        .await
        .is_err()
    {
        return Reading::Unreadable;
    }
    match report(&bytes) {
        Ok(Report::Contact { x, y }) => point(x, y).map_or(Reading::Unreadable, Reading::Rests),
        Ok(Report::Released) => Reading::Lifted,
        Err(_) => Reading::Unreadable,
    }
}

/// Reads the controller on a period until it stays unreadable.
///
/// An unreadable report says nothing about the finger, so it changes no contact.
/// After as many unreadable reports in a row as the publisher's driver tries, the task cancels the contact.
async fn follow(
    system: &System,
    time: &impl Timebase,
    controller: &mut (impl ControllerIo + ClockIo + PowerIo + MotionIo + PlaybackIo + CaptureIo),
    peers: &mut Peers,
) {
    let mut resting = false;
    let mut unreadable = 0_u8;
    let mut next = time.now();
    loop {
        next = Micros(next.0.saturating_add(u64::from(CONTROLLER_PERIOD_US)));
        time.wait_until(next).await;
        let reading = read(controller, time).await;
        if let Some(clock) = write_owed(system, time, controller) {
            peers.report.answers.clock = clock;
        }
        peers.poll(system, time, controller).await;
        let at = time.now();
        if at > next {
            next = at;
        }
        match reading {
            Reading::Rests(point) => {
                unreadable = 0;
                resting = true;
                let contact = Some(point);
                system
                    .events
                    .send(Event::Contact(ContactSample { at, contact }))
                    .await;
            }
            Reading::Lifted => {
                unreadable = 0;
                if resting {
                    resting = false;
                    let contact = None;
                    system
                        .events
                        .send(Event::Contact(ContactSample { at, contact }))
                        .await;
                }
            }
            Reading::Unreadable => {
                unreadable += 1;
                if unreadable >= ATTEMPTS {
                    if resting {
                        system.events.send(Event::ContactLost(at)).await;
                    }
                    return;
                }
            }
        }
    }
}

/// Owns the shared bus, starts the capacitive controller, and passes each of its readings to the core.
///
/// The task reads on a period, as the publisher's examples do, so a lift arrives without an interrupt.
/// The bus has this one owner, so each later device of the bus joins this task between two readings.
/// It reads the real-time clock once in each run, and it writes each owed host time between two readings or after a restart pause.
/// It reads the power manager every two seconds at the same places, so a dead controller leaves the battery reading alone.
/// It sets up the motion sensor once in each run and reads it every 100 ms at the same places.
pub async fn bus_task(
    system: &System,
    time: &impl Timebase,
    mut bus: impl ControllerIo + ClockIo + PowerIo + MotionIo + PlaybackIo + CaptureIo,
) -> Infallible {
    let clock = keep_time(system, time, &mut bus).await;
    let (motion, answer) = Sensor::set_up(time, &mut bus);
    let mut peers = Peers {
        output: Output::Closed,
        input: Input::Closed,
        next_power: time.now(),
        motion,
        report: BusReport {
            battery: Battery::Unread,
            answers: BusAnswers {
                power: Answer::Unread,
                motion: answer,
                clock,
            },
        },
        passed: None,
    };
    loop {
        if start(&mut bus, time).await.is_ok() {
            follow(system, time, &mut bus, &mut peers).await;
        } else {
            // A silent controller leaves the sounds alone, so the pause serves each ask of the audio task.
            let until = Micros(time.now().0.saturating_add(RESTART_PAUSE_US));
            peers.serve_until(system, time, &mut bus, until).await;
        }
        if let Some(clock) = write_owed(system, time, &mut bus) {
            peers.report.answers.clock = clock;
        }
        peers.poll(system, time, &mut bus).await;
    }
}

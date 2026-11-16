use crate::{
    pace::{RESTART_PAUSE_US, pause, pause_ms},
    ports::{ClockIo, ControllerFault, ControllerIo, MotionIo, PowerIo, Timebase},
    state::System,
};
use core::convert::Infallible;
use cst9217::{
    ATTEMPTS, REPORT_BYTES, REPORT_EXCHANGE, RESET, Report, ResetStep, START, Step, report,
};
use device_core::{
    app::Event,
    input::{
        contact::{ContactSample, Point},
        motion::{Motion, MotionSample},
    },
    power::{Battery, Charge, StateOfCharge},
    time::Micros,
};
use p4knob_bsp::{
    contact::point,
    timing::{CONTROLLER_PERIOD_US, MOTION, MOTION_PERIOD_US},
};
use pcf85063::{Kept, READ_BYTES, READ_START};

const SECOND_US: u64 = 1_000_000;

/// How often the bus task reads the power manager.
const POWER_PERIOD_US: u64 = 2_000_000;

/// The other devices of the bus, which the task reads between two contact readings and after a restart pause.
struct Peers {
    power: Power,
    /// The motion sensor once its setup holds.
    motion: Option<Sensor>,
}

impl Peers {
    /// Reads each device whose period passed.
    async fn poll(
        &mut self,
        system: &System,
        time: &impl Timebase,
        bus: &mut (impl PowerIo + MotionIo),
    ) {
        self.power.poll(system, time, bus);
        if let Some(motion) = self.motion.as_mut() {
            motion.poll(system, time, bus).await;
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
    fn set_up(time: &impl Timebase, sensor: &mut impl MotionIo) -> Option<Self> {
        let mut identity = [0];
        sensor
            .read(qmi8658::IDENTITY_REGISTER, &mut identity)
            .ok()?;
        if identity != [qmi8658::IDENTITY] {
            return None;
        }
        for write in qmi8658::SETUP {
            sensor.write(write).ok()?;
        }
        Some(Self {
            next: time.now(),
            motion: Motion::new(MOTION),
        })
    }

    /// Reads the sensor once its period passed, and passes a motion to the core.
    ///
    /// A refused reading leaves the detector as it is.
    async fn poll(&mut self, system: &System, time: &impl Timebase, sensor: &mut impl MotionIo) {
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
            return;
        }
        let qmi8658::Sample { x, y, z } = qmi8658::sample(bytes);
        let (motion, moved) = self.motion.sample(MotionSample { at: now, x, y, z });
        self.motion = motion;
        if moved {
            system.events.send(Event::Motion(now)).await;
        }
    }
}

/// The battery that the bus task read last and the instant of its next reading.
struct Power {
    next: Micros,
    battery: Battery,
}

impl Power {
    /// Reads the power manager once its period passed, and passes a changed battery to the core task.
    fn poll(&mut self, system: &System, time: &impl Timebase, power: &mut impl PowerIo) {
        let now = time.now();
        if now < self.next {
            return;
        }
        self.next = Micros(now.0.saturating_add(POWER_PERIOD_US));
        let battery = read_battery(power);
        if battery != self.battery {
            self.battery = battery;
            system.batteries.signal(battery);
        }
    }
}

/// Reads the registers of the power manager, each in its own transfer, and states the battery.
///
/// A refused transfer or a reading of another chip states that the device read no battery.
fn read_battery(power: &mut impl PowerIo) -> Battery {
    let mut values = [0; axp2101::REGISTERS.len()];
    for (value, register) in values.iter_mut().zip(axp2101::REGISTERS) {
        let Ok(read) = power.read(register) else {
            return Battery::Unread;
        };
        *value = read;
    }
    match axp2101::read(values) {
        Ok(axp2101::Reading::Absent) => Battery::Absent,
        // The codec refuses a percentage past 100, so every reading names a state of charge.
        Ok(axp2101::Reading::Present { percent, charge }) => {
            StateOfCharge::new(percent).map_or(Battery::Unread, |level| Battery::Present {
                level,
                charge: match charge {
                    axp2101::Charge::Charging => Charge::Charging,
                    axp2101::Charge::Charged => Charge::Charged,
                    axp2101::Charge::Discharging => Charge::Discharging,
                    axp2101::Charge::Idle => Charge::Idle,
                },
            })
        }
        Err(_) => Battery::Unread,
    }
}

/// Reads the real-time clock once, and a kept time sets the clock of the core with the instant of the read.
///
/// A refused transfer or a reading without a time leaves the clock of the core as it is.
async fn keep_time(system: &System, time: &impl Timebase, clock: &mut impl ClockIo) {
    let mut registers = [0; READ_BYTES];
    if clock.write(&[READ_START]).is_err() || clock.read(&mut registers).is_err() {
        return;
    }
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
}

/// Writes the host time that the clock is owed, moved on by the whole seconds since its arrival.
///
/// A refused write leaves without a retry, so a dead chip costs one transfer for each host time.
fn write_owed(system: &System, time: &impl Timebase, clock: &mut impl ClockIo) {
    let Some((kept, arrived)) = system.clock_writes.try_take() else {
        return;
    };
    let moved = Kept {
        seconds: kept.seconds + time.now().forward_since(arrived) / SECOND_US,
        ..kept
    };
    if let Ok(bytes) = pcf85063::write(moved) {
        let _dropped = clock.write(&bytes);
    }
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
    controller: &mut (impl ControllerIo + ClockIo + PowerIo + MotionIo),
    peers: &mut Peers,
) {
    let mut resting = false;
    let mut unreadable = 0_u8;
    let mut next = time.now();
    loop {
        next = Micros(next.0.saturating_add(u64::from(CONTROLLER_PERIOD_US)));
        time.wait_until(next).await;
        let reading = read(controller, time).await;
        write_owed(system, time, controller);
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
    mut bus: impl ControllerIo + ClockIo + PowerIo + MotionIo,
) -> Infallible {
    keep_time(system, time, &mut bus).await;
    let mut peers = Peers {
        power: Power {
            next: time.now(),
            battery: Battery::Unread,
        },
        motion: Sensor::set_up(time, &mut bus),
    };
    loop {
        if start(&mut bus, time).await.is_ok() {
            follow(system, time, &mut bus, &mut peers).await;
        } else {
            pause(time, RESTART_PAUSE_US).await;
        }
        write_owed(system, time, &mut bus);
        peers.poll(system, time, &mut bus).await;
    }
}

use crate::{
    ports::{ControllerFault, ControllerIo, Timebase},
    state::System,
};
use core::convert::Infallible;
use cst9217::{
    ATTEMPTS, REPORT_BYTES, REPORT_EXCHANGE, RESET, Report, ResetStep, START, Step, report,
};
use device_core::{
    app::Event,
    input::contact::{ContactSample, Point},
    time::Micros,
};
use p4knob_bsp::{contact::point, timing::CONTROLLER_PERIOD_US};

/// How long the task waits before it starts a controller again that took no start.
const RESTART_PAUSE_US: u64 = 1_000_000;
/// The bytes of the three answers that the start sequence reads.
const START_ANSWER_BYTES: usize = 12;

/// What one reading says about the finger.
enum Reading {
    Rests(Point),
    Lifted,
    /// The controller gave no report that the task can read.
    Unreadable,
}

async fn pause(time: &impl Timebase, duration_us: u64) {
    time.wait_until(Micros(time.now().0.saturating_add(duration_us)))
        .await;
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
            Step::Wait { ms } => pause(time, u64::from(ms) * 1_000).await,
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
            ResetStep::Wait { ms } => pause(time, u64::from(ms) * 1_000).await,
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
async fn follow(system: &System, time: &impl Timebase, controller: &mut impl ControllerIo) {
    let mut resting = false;
    let mut unreadable = 0_u8;
    let mut next = time.now();
    loop {
        next = Micros(next.0.saturating_add(u64::from(CONTROLLER_PERIOD_US)));
        time.wait_until(next).await;
        let reading = read(controller, time).await;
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

/// Starts the capacitive controller and passes each of its readings to the core.
///
/// The task reads on a period, as the publisher's examples do, so a lift arrives without an interrupt.
pub async fn controller_task(
    system: &System,
    time: &impl Timebase,
    mut controller: impl ControllerIo,
) -> Infallible {
    loop {
        if start(&mut controller, time).await.is_ok() {
            follow(system, time, &mut controller).await;
        } else {
            pause(time, RESTART_PAUSE_US).await;
        }
    }
}

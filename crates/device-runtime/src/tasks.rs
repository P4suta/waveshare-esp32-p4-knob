use crate::{
    board::{Board, Ports},
    controller::controller_task,
    display::display_task,
    motor::{motor_task, stored},
    ports::{HidIo, KeysIo, KnobIo, Timebase},
    state::{Outgoing, Scene, System},
};
use core::convert::Infallible;
use device_core::{
    app::{App, Event, Transition},
    binding::Profile,
    settings::Settings,
    time::Micros,
};
use device_ui::canvas::PIXELS;
use embassy_futures::{
    join::{join3, join4},
    select::{Either, select},
};
use p4knob_bsp::timing::{TICK_US, TUNING};

/// Runs every task of the device on the given board and never returns.
///
/// One thread polls the returned future, and each task keeps running when another one waits.
/// The tasks borrow the frame that they draw, so the returned future stays small.
pub async fn run<P: Ports>(
    board: Board<P>,
    profile: &Profile,
    pixels: &mut [u8; PIXELS],
) -> Infallible {
    let Board {
        time,
        knob,
        keys,
        controller,
        panel,
        motor,
        mut store,
        hid,
    } = board;
    let system = System::new();
    let settings = stored(&mut store);
    let inputs = join4(
        knob_task(&system, knob),
        keys_task(&system, keys),
        controller_task(&system, &time, controller),
        tick_task(&system, &time),
    );
    let outputs = join3(
        hid_task(&system, hid),
        display_task(&system, &time, panel, pixels, profile, settings),
        motor_task(&system, &time, motor, settings.haptics()),
    );
    let ((never, ..), ..) = join3(inputs, app_task(&system, profile, settings), outputs).await;
    never
}

/// Passes each queued knob sample to the core.
async fn knob_task(system: &System, mut knob: impl KnobIo) -> Infallible {
    loop {
        let sample = knob.next().await;
        system.events.send(Event::Knob(sample)).await;
    }
}

/// Passes each queued key sample to the core.
async fn keys_task(system: &System, mut keys: impl KeysIo) -> Infallible {
    loop {
        let sample = keys.next().await;
        system.events.send(Event::Keys(sample)).await;
    }
}

/// Passes the time to the core, so a wait completes without another input.
async fn tick_task(system: &System, time: &impl Timebase) -> Infallible {
    let mut next = time.now();
    loop {
        next = Micros(next.0.saturating_add(u64::from(TICK_US)));
        time.wait_until(next).await;
        let now = time.now();
        if now > next {
            next = now;
        }
        // A full queue holds inputs that carry their own time, so the core needs no tick then.
        let _ = system.events.try_send(Event::Tick(now));
    }
}

/// Runs the core and hands each report that it asks for to the link task.
async fn app_task(system: &System, profile: &Profile, settings: Settings) -> Infallible {
    let mut app = App::new(TUNING, profile.home(), settings);
    let mut link_changes = 0_u32;
    loop {
        let event = system.events.receive().await;
        if matches!(event, Event::LinkUp | Event::LinkDown) {
            link_changes = link_changes.wrapping_add(1);
        }
        let Transition { state, effects } = app.transition(profile, event);
        app = state;
        if effects.haptic.is_some() {
            system.haptic.signal(());
        }
        if effects.view.is_some() || effects.settings.is_some() {
            system.scene.signal(Scene {
                view: app.view(),
                settings: app.settings(),
            });
        }
        if let Some(report) = effects.send {
            system
                .outbox
                .send(Outgoing {
                    link_changes,
                    report,
                })
                .await;
        }
    }
}

/// Reports each link change to the core and sends each report that the core asks for.
///
/// The core asks for a report under the link changes that it has taken.
/// A report from before a change that the core hasn't taken yet belongs to an earlier link, so it goes nowhere.
async fn hid_task(system: &System, mut hid: impl HidIo) -> Infallible {
    let mut link_changes = 0_u32;
    loop {
        match select(hid.changed(), system.outbox.receive()).await {
            Either::First(up) => {
                link_changes = link_changes.wrapping_add(1);
                let change = if up { Event::LinkUp } else { Event::LinkDown };
                system.events.send(change).await;
            }
            Either::Second(outgoing) => {
                if outgoing.link_changes == link_changes && hid.send(outgoing.report).await.is_ok()
                {
                    system.events.send(Event::Sent).await;
                }
            }
        }
    }
}

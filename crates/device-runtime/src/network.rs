//! The task that joins the network of the kept credentials and synchronizes the clock over it.

use crate::{
    ports::{CredentialsStore, NetworkTime, TimeFault, Timebase, WifiChange, WifiIo},
    state::System,
};
use core::{convert::Infallible, future::pending};
use device_core::{
    app::Event,
    diagnostics::{TimeSync, WifiReading},
    time::Micros,
    wifi::{self, Credentials, RECORD_CAPACITY, Station, StationAsk, StationEvent},
};
use embassy_futures::select::{Either4, select4};

/// The ports that the network task owns, with the store that it shares with the serial task.
pub struct NetworkPorts<'a, C, W, T> {
    pub credentials: &'a C,
    pub wifi: W,
    pub time: T,
}

/// The credentials that the store keeps, or none when it gives no record that the decoder of the core accepts.
///
/// The record stays in this frame, so no byte of it lives across a wait of the tasks.
fn kept(credentials: &impl CredentialsStore) -> Option<Credentials> {
    let mut record = [0; RECORD_CAPACITY];
    let length = credentials.load(&mut record).ok()?;
    wifi::decode(record.get(..length)?).ok()
}

/// Hands the bytes of the kept credentials to the radio, and reports whether the store gave valid credentials.
fn join_kept(credentials: &impl CredentialsStore, wifi: &mut impl WifiIo) -> bool {
    let Some(credentials) = kept(credentials) else {
        return false;
    };
    let revealed = credentials.reveal();
    wifi.join(revealed.ssid, revealed.passphrase);
    true
}

/// Completes at an instant, or never without one.
async fn until(time: &impl Timebase, due: Option<Micros>) {
    match due {
        Some(at) => time.wait_until(at).await,
        None => pending().await,
    }
}

/// Asks the network for the time when the station owes the clock an ask, and waits forever otherwise.
async fn asked(clock: &mut impl NetworkTime, owed: bool) -> Result<u64, TimeFault> {
    if owed {
        clock.synchronize().await
    } else {
        pending().await
    }
}

/// What reached the network task.
enum Woke {
    Radio(WifiChange),
    Credentials,
    Due,
    Time(Result<u64, TimeFault>),
}

/// Joins the network of the kept credentials, follows its link, and synchronizes the clock while the link is up.
///
/// The station of the core decides each join, leave, wait, and synchronization, and this task carries them out.
/// The store gives the credentials again for each join, so their bytes never wait in the task.
/// A store that gives no valid credentials for a join counts as forgotten.
/// A keep or a forget of the serial task reads the store again, and a network time reaches the core as a network time event.
/// Each answer of the clock reaches the station, which decides when to ask again.
pub async fn network_task(
    system: &System,
    time: &impl Timebase,
    ports: NetworkPorts<'_, impl CredentialsStore, impl WifiIo, impl NetworkTime>,
) -> Infallible {
    let NetworkPorts {
        credentials,
        mut wifi,
        time: mut clock,
    } = ports;
    let mut reading = WifiReading::START;
    // The end of the wait that the station asked for, and whether a joined link owes the clock an ask for the time.
    let mut due = None;
    let mut owed = false;
    // Whether the link was up at the last signal to the broker task.
    let mut online = false;
    let mut event = kept(credentials).map(|_| StationEvent::Kept);
    loop {
        while let Some(happened) = event.take() {
            let (station, ask) = reading.station.take(happened);
            if station != reading.station {
                (due, owed) = (None, false);
            }
            reading.station = station;
            let up = matches!(station, Station::Up { .. });
            if up != online {
                online = up;
                system.online.signal(up);
            }
            match ask {
                Some(StationAsk::Join) => {
                    if !join_kept(credentials, &mut wifi) {
                        event = Some(StationEvent::Forgotten);
                    }
                }
                Some(StationAsk::Leave) => wifi.leave(),
                Some(StationAsk::Wait(wait_us)) => {
                    due = Some(Micros(time.now().0.saturating_add(wait_us)));
                }
                Some(StationAsk::Synchronize) => owed = true,
                None => {}
            }
        }
        system.wifi.set(reading);
        let woke = match select4(
            wifi.changed(),
            system.credentials.wait(),
            until(time, due),
            asked(&mut clock, owed),
        )
        .await
        {
            Either4::First(change) => Woke::Radio(change),
            Either4::Second(()) => Woke::Credentials,
            Either4::Third(()) => Woke::Due,
            Either4::Fourth(answer) => Woke::Time(answer),
        };
        event = match woke {
            Woke::Radio(WifiChange::Joined) => Some(StationEvent::Joined),
            Woke::Radio(WifiChange::Failed) => Some(StationEvent::Failed),
            Woke::Radio(WifiChange::Lost) => Some(StationEvent::Lost),
            Woke::Credentials => Some(if kept(credentials).is_some() {
                StationEvent::Kept
            } else {
                StationEvent::Forgotten
            }),
            Woke::Due => {
                // A station that keeps its state after the wait would otherwise wake at the same instant again.
                due = None;
                Some(StationEvent::Waited)
            }
            Woke::Time(answer) => {
                owed = false;
                Some(match answer {
                    Ok(seconds) => {
                        let at = time.now();
                        system.events.send(Event::NetworkTime { seconds, at }).await;
                        reading.time = TimeSync::Synced;
                        StationEvent::Synchronized
                    }
                    Err(TimeFault) => {
                        reading.time = TimeSync::Failed;
                        StationEvent::Unsynchronized
                    }
                })
            }
        };
    }
}

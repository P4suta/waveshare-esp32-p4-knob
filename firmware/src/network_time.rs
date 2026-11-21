//! The time protocol client of the framework behind the network time port.

use crate::time;
use core::cell::Cell;
use critical_section::Mutex;
use device_core::time::Micros;
use device_runtime::ports::{NetworkTime, TimeFault};
use embassy_time::Timer;
use esp_idf_svc::sntp::{EspSntp, SntpConf};
use std::time::Duration;

/// The longest wait for an answer, which covers the start delay and one retry of the client.
const SYNC_LIMIT: Duration = Duration::from_secs(30);
/// The time between two looks for the answer of the client.
const POLL_MILLISECONDS: u64 = 200;

/// The universal time that the client set at its last callback, with the clock instant of that callback.
static SYNCED: Mutex<Cell<Option<(Duration, Micros)>>> = Mutex::new(Cell::new(None));

/// The client of the time protocol of the framework, which asks the default servers of the vendored `esp-idf-svc`.
///
/// Each ask starts a new client, which asks at once, and the client stops when the ask ends.
/// The client hands the time that it set to a callback, and the clock rule names the instant of that callback.
/// The port adds the clock time since the callback, because the system time of the framework follows the timer that steps back.
#[derive(Debug, Clone, Copy, Default)]
pub struct SntpTime;

impl NetworkTime for SntpTime {
    async fn synchronize(&mut self) -> Result<u64, TimeFault> {
        critical_section::with(|section| SYNCED.borrow(section).set(None));
        let _client = EspSntp::new_with_callback(&SntpConf::default(), |since_epoch| {
            let at = time::now();
            critical_section::with(|section| SYNCED.borrow(section).set(Some((since_epoch, at))));
        })
        .map_err(|error| {
            log::warn!("time client failed to start: {error}");
            TimeFault
        })?;
        let started = time::now();
        loop {
            if let Some((since_epoch, at)) =
                critical_section::with(|section| SYNCED.borrow(section).get())
            {
                let seconds = since_epoch
                    .saturating_add(Duration::from_micros(time::now().forward_since(at)))
                    .as_secs();
                log::info!("time client synchronized the clock at {seconds} seconds");
                return Ok(seconds);
            }
            if time::since(started) > SYNC_LIMIT {
                log::warn!("time client got no answer");
                return Err(TimeFault);
            }
            Timer::after_millis(POLL_MILLISECONDS).await;
        }
    }
}

//! The time protocol client of the framework behind the network time port.

use crate::time;
use device_runtime::ports::{NetworkTime, TimeFault};
use embassy_time::Timer;
use esp_idf_svc::sntp::{EspSntp, SyncStatus};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The longest wait for an answer, which covers the start delay and one retry of the client.
const SYNC_LIMIT: Duration = Duration::from_secs(30);
/// The time between two reads of the status of the client.
const POLL_MILLISECONDS: u64 = 200;

/// The client of the time protocol of the framework, which asks the default servers of the vendored `esp-idf-svc`.
///
/// Each ask starts a new client, which asks at once, and the client stops when the ask ends.
/// The client sets the system time of the framework, and the port reads the whole seconds of that time.
#[derive(Debug, Clone, Copy, Default)]
pub struct SntpTime;

impl NetworkTime for SntpTime {
    async fn synchronize(&mut self) -> Result<u64, TimeFault> {
        let client = EspSntp::new_default().map_err(|error| {
            log::warn!("time client failed to start: {error}");
            TimeFault
        })?;
        let started = time::now();
        // The client reports a completed synchronization once and then counts as reset, so the wait reads its status alone.
        while client.get_sync_status() != SyncStatus::Completed {
            if time::since(started) > SYNC_LIMIT {
                log::warn!("time client got no answer");
                return Err(TimeFault);
            }
            Timer::after_millis(POLL_MILLISECONDS).await;
        }
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| TimeFault)?
            .as_secs();
        log::info!("time client synchronized the clock at {seconds} seconds");
        Ok(seconds)
    }
}

#![expect(
    unsafe_code,
    reason = "esp-extconn exposes its start function through C alone"
)]

use core::sync::atomic::{AtomicU8, Ordering};
use esp_idf_svc::sys::{self, EspError, esp};
use std::{thread, time::Duration};

/// No start of the coprocessor runs, and none succeeded.
const OFF: u8 = 0;
/// A thread starts the coprocessor.
const STARTING: u8 = 1;
/// The coprocessor runs its radio firmware.
const RUNNING: u8 = 2;
/// How often a thread that waits for the start of another thread looks again.
const WAIT: Duration = Duration::from_millis(20);

/// The state of the coprocessor, which every radio adapter shares.
static STATE: AtomicU8 = AtomicU8::new(OFF);

/// Proof that the coprocessor runs its radio firmware.
///
/// The Wi-Fi and Bluetooth drivers and the card host borrow this value, because each fails without the link.
#[derive(Debug)]
pub struct RadioLink(());

impl RadioLink {
    /// Loads the radio firmware into the coprocessor and starts both transports, or joins the start of another thread.
    ///
    /// One start serves every adapter: a call after a successful start returns at once, and a call during the start of another thread waits for it.
    /// A failed start leaves the next call to start again.
    ///
    /// # Errors
    ///
    /// Returns the component's error when the coprocessor doesn't answer or a transport fails to start.
    pub fn start() -> Result<Self, EspError> {
        loop {
            match STATE.compare_exchange(OFF, STARTING, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => {
                    let started = Self::boot();
                    STATE.store(
                        if started.is_ok() { RUNNING } else { OFF },
                        Ordering::Release,
                    );
                    return started.map(|()| Self(()));
                }
                Err(RUNNING) => return Ok(Self(())),
                Err(_) => thread::sleep(WAIT),
            }
        }
    }

    fn boot() -> Result<(), EspError> {
        let mut config = sys::esp_extconn_config_t {
            recv_task_stack: sys::ESP_EXT_CONN_RECV_TASK_STACK,
            recv_task_prio: sys::ESP_EXT_CONN_RECV_TASK_PRIO,
            recv_task_core: sys::ESP_EXT_CONN_RECV_TASK_CORE,
            wifi_task_stack: sys::ESP_EXT_CONN_WIFI_TASK_STACK,
            wifi_task_prio: sys::ESP_EXT_CONN_WIFI_TASK_PRIO,
            wifi_task_core: sys::ESP_EXT_CONN_WIFI_TASK_CORE,
            bt_task_stack: sys::ESP_EXT_CONN_BT_TASK_STACK,
            bt_task_prio: sys::ESP_EXT_CONN_BT_TASK_PRIO,
            bt_task_core: sys::ESP_EXT_CONN_BT_TASK_CORE,
        };
        // SAFETY: `config` is valid for the whole call, and the component reads it before returning.
        esp!(unsafe { sys::esp_extconn_init(&mut config) })
    }
}

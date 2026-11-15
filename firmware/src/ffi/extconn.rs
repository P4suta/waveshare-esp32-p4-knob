#![expect(
    unsafe_code,
    reason = "esp-extconn exposes its start function through C alone"
)]

use esp_idf_svc::sys::{self, EspError, esp};

/// Proof that the coprocessor runs its radio firmware.
///
/// The Wi-Fi and Bluetooth drivers and the card host borrow this value, because each fails without the link.
#[derive(Debug)]
pub struct RadioLink(());

impl RadioLink {
    /// Loads the radio firmware into the coprocessor and starts both transports.
    ///
    /// # Errors
    ///
    /// Returns the component's error when the coprocessor doesn't answer or a transport fails to start.
    pub fn start() -> Result<Self, EspError> {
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
        esp!(unsafe { sys::esp_extconn_init(&mut config) })?;
        Ok(Self(()))
    }
}

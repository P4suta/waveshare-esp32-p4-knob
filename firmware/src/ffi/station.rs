#![expect(
    unsafe_code,
    reason = "the framework takes the octets of a network name through C alone"
)]

use esp_idf_svc::sys::{self, EspError, esp};

/// The station settings of one network, which hold the name and the passphrase as octets.
///
/// The settings hold the passphrase, so they have no debug form.
pub struct Station(sys::wifi_sta_config_t);

impl Station {
    /// The settings for a network name and a passphrase, or for an open network without a passphrase.
    ///
    /// Returns none for a name or a passphrase longer than its field of the framework, which the core refuses before.
    #[must_use]
    pub fn new(ssid: &[u8], passphrase: Option<&[u8]>) -> Option<Self> {
        let mut settings = sys::wifi_sta_config_t {
            // The vendored `esp-idf-svc` takes these values for a station that names no scan method.
            scan_method: sys::wifi_scan_method_t_WIFI_ALL_CHANNEL_SCAN,
            sort_method: sys::wifi_sort_method_t_WIFI_CONNECT_AP_BY_SIGNAL,
            threshold: sys::wifi_scan_threshold_t {
                rssi: -127,
                authmode: match passphrase {
                    Some(_) => sys::wifi_auth_mode_t_WIFI_AUTH_WPA2_PSK,
                    None => sys::wifi_auth_mode_t_WIFI_AUTH_OPEN,
                },
                ..Default::default()
            },
            ..Default::default()
        };
        settings.ssid.get_mut(..ssid.len())?.copy_from_slice(ssid);
        if let Some(passphrase) = passphrase {
            settings
                .password
                .get_mut(..passphrase.len())?
                .copy_from_slice(passphrase);
        }
        Some(Self(settings))
    }

    /// Hands the settings to the driver of the framework for the next connect.
    ///
    /// # Errors
    ///
    /// Returns the error of the framework, such as one for a driver that hasn't started.
    pub fn apply(&self) -> Result<(), EspError> {
        let mut settings = sys::wifi_config_t { sta: self.0 };
        // SAFETY: `settings` is a valid station configuration for the whole call, and the framework copies it before it returns.
        esp!(unsafe { sys::esp_wifi_set_config(sys::wifi_interface_t_WIFI_IF_STA, &mut settings) })
    }
}

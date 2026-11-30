#![expect(
    unsafe_code,
    reason = "the framework sets the static random address, advertises from it, and keeps or removes a bond through C alone"
)]

use esp_idf_svc::sys::{self, EspError, esp};

/// The shortest advertising interval, in steps of 0.625 ms, which the bring-up program also takes.
const SHORTEST_INTERVAL: u16 = 0x20;
/// The longest advertising interval, in steps of 0.625 ms.
const LONGEST_INTERVAL: u16 = 0x40;

/// The base address of the chip, which the core derives the address of each host slot from.
///
/// # Errors
///
/// Returns the error of the framework when the fuses hold no base address.
pub fn chip_address() -> Result<[u8; 6], EspError> {
    let mut address = [0; 6];
    // SAFETY: the framework writes six bytes into the array during the call.
    esp!(unsafe { sys::esp_efuse_mac_get_default(address.as_mut_ptr()) })?;
    Ok(address)
}

/// Sets the static random address that the next advertising takes.
///
/// The stack refuses the address while it advertises, so the caller stops the advertising first.
/// The stack reports the end of the change as an event.
///
/// # Errors
///
/// Returns the error of the framework when the stack refuses the address.
pub fn set_static_address(mut address: [u8; 6]) -> Result<(), EspError> {
    // SAFETY: the stack copies the six bytes before the call returns.
    esp!(unsafe { sys::esp_ble_gap_set_rand_addr(address.as_mut_ptr()) })
}

/// Advertises from the static random address to any central, which may connect.
///
/// The advertising data that the wrapper of the generic access profile sets states whether hosts that look for a new device find it.
///
/// # Errors
///
/// Returns the error of the framework when the stack refuses the advertising.
pub fn advertise() -> Result<(), EspError> {
    let mut parameters = sys::esp_ble_adv_params_t {
        adv_int_min: SHORTEST_INTERVAL,
        adv_int_max: LONGEST_INTERVAL,
        adv_type: sys::esp_ble_adv_type_t_ADV_TYPE_IND,
        own_addr_type: sys::esp_ble_addr_type_t_BLE_ADDR_TYPE_RANDOM,
        channel_map: sys::esp_ble_adv_channel_t_ADV_CHNL_ALL,
        adv_filter_policy: sys::esp_ble_adv_filter_t_ADV_FILTER_ALLOW_SCAN_ANY_CON_ANY,
        ..Default::default()
    };
    // SAFETY: the stack copies the parameters before the call returns.
    esp!(unsafe { sys::esp_ble_gap_start_advertising(&mut parameters) })
}

/// Marks the bond of a peer as excepted from the eviction of the stack, which keeps the mark in its storage.
///
/// # Errors
///
/// Returns the error of the framework when the stack holds no such bond or the excepted bonds reached their limit.
/// The framework release `v6.1` offers no mark and returns `ESP_ERR_NOT_SUPPORTED`.
#[cfg(esp_idf_version_major = "5")]
pub fn protect_bond(mut address: [u8; 6]) -> Result<(), EspError> {
    // SAFETY: the stack reads the six bytes during the call.
    esp!(unsafe { sys::esp_ble_gap_set_bond_device_except(address.as_mut_ptr(), true) })
}

/// Marks the bond of a peer as excepted from the eviction of the stack, which the framework release `v6.1` doesn't offer.
///
/// # Errors
///
/// Returns `ESP_ERR_NOT_SUPPORTED`.
#[cfg(not(esp_idf_version_major = "5"))]
pub fn protect_bond(_address: [u8; 6]) -> Result<(), EspError> {
    Err(EspError::from_infallible::<{ sys::ESP_ERR_NOT_SUPPORTED }>())
}

/// Removes the bond of a peer from the stack and its storage.
///
/// # Errors
///
/// Returns the error of the framework when the stack holds no such bond.
pub fn forget_bond(mut address: [u8; 6]) -> Result<(), EspError> {
    // SAFETY: the stack copies the six bytes before the call returns.
    esp!(unsafe { sys::esp_ble_remove_bond_device(address.as_mut_ptr()) })
}

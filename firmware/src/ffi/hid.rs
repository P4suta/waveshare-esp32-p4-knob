#![expect(
    unsafe_code,
    reason = "the framework exposes its Bluetooth input device profile through C alone"
)]

use crate::report::ConsumerUsage;
use core::{
    ffi::{CStr, c_void},
    ptr::{self, NonNull},
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};
use esp_idf_svc::sys::{self, ESP_ERR_INVALID_SIZE, ESP_ERR_INVALID_STATE, EspError, esp};

const VENDOR: u16 = 0x1209;
const PRODUCT: u16 = 0x0001;
const RELEASE: u16 = 0x0100;
const MANUFACTURER: &CStr = c"P4 knob firmware";
const SERIAL: &CStr = c"bring-up";
const KEYBOARD_MINOR_CLASS: u32 = 0x10;

const STARTED: u32 = 1 << 0;
const CONNECTED: u32 = 1 << 1;
const DISCONNECTED: u32 = 1 << 2;

static CLAIMED: AtomicBool = AtomicBool::new(false);
static PENDING: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    LowEnergy,
    Classic,
}

impl Transport {
    const fn native(self) -> sys::esp_hid_transport_t {
        match self {
            Self::LowEnergy => sys::esp_hid_transport_t_ESP_HID_TRANSPORT_BLE,
            Self::Classic => sys::esp_hid_transport_t_ESP_HID_TRANSPORT_BT,
        }
    }
}

/// Profile events that arrived since the previous read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Events(u32);

impl Events {
    #[must_use]
    pub const fn started(self) -> bool {
        self.0 & STARTED != 0
    }

    #[must_use]
    pub const fn connected(self) -> bool {
        self.0 & CONNECTED != 0
    }

    #[must_use]
    pub const fn disconnected(self) -> bool {
        self.0 & DISCONNECTED != 0
    }
}

extern "C" fn record(
    _argument: *mut c_void,
    _base: sys::esp_event_base_t,
    event: i32,
    _data: *mut c_void,
) {
    let bit = match event {
        sys::esp_hidd_event_t_ESP_HIDD_START_EVENT => STARTED,
        sys::esp_hidd_event_t_ESP_HIDD_CONNECT_EVENT => CONNECTED,
        sys::esp_hidd_event_t_ESP_HIDD_DISCONNECT_EVENT => DISCONNECTED,
        _ => 0,
    };
    PENDING.fetch_or(bit, Ordering::AcqRel);
}

/// One report that the framework's parser finds in the shared report descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedReport {
    pub identifier: u8,
    pub kind: u8,
    pub protocol: u8,
    pub bytes: u16,
}

/// Parses the shared report descriptor as the profile does when it starts.
///
/// Returns `None` when the parser rejects the descriptor.
#[must_use]
pub fn parsed_reports() -> Option<Vec<ParsedReport>> {
    let mut length = 0;
    // SAFETY: the function writes the length and returns immutable bytes that live as long as the program.
    let data = unsafe { sys::knob_usb_hid_report_descriptor(&mut length) };
    // SAFETY: `data` holds `length` readable bytes, and the parser allocates its own result.
    let map = NonNull::new(unsafe { sys::esp_hid_parse_report_map(data, length) })?;
    // SAFETY: the parser returned a valid map, and the free call below runs after the last read.
    let description = unsafe { map.as_ref() };
    let reports = if description.reports.is_null() {
        Vec::new()
    } else {
        // SAFETY: the map holds `reports_len` initialized items at `reports`.
        let items = unsafe {
            core::slice::from_raw_parts(description.reports, usize::from(description.reports_len))
        };
        items
            .iter()
            .map(|item| ParsedReport {
                identifier: item.report_id,
                kind: item.report_type,
                protocol: item.protocol_mode,
                bytes: item.value_len,
            })
            .collect()
    };
    // SAFETY: the map came from the parser, and no reference to it outlives this call.
    unsafe { sys::esp_hid_free_report_map(map.as_ptr()) };
    Some(reports)
}

/// The Bluetooth input device that the framework's profile component serves.
///
/// The Bluetooth host has to run before the device starts, and one program holds one device.
/// The device serves the report descriptor of the USB input interface, so both links share report identifiers.
#[derive(Debug)]
pub struct HidDevice {
    device: NonNull<sys::esp_hidd_dev_t>,
    transport: Transport,
}

impl HidDevice {
    /// Registers the profile on one transport and reports its progress through [`HidDevice::events`].
    ///
    /// # Errors
    ///
    /// Returns the framework's error when a device already exists, the host rejects a setting, or the profile fails to start.
    pub fn start(transport: Transport, name: &CStr) -> Result<Self, EspError> {
        if CLAIMED.swap(true, Ordering::AcqRel) {
            return Err(EspError::from_infallible::<ESP_ERR_INVALID_STATE>());
        }
        Self::register(transport, name).inspect_err(|_| CLAIMED.store(false, Ordering::Release))
    }

    fn register(transport: Transport, name: &CStr) -> Result<Self, EspError> {
        match transport {
            Transport::LowEnergy => {
                // SAFETY: the handler is a function of the profile component, which stays linked.
                esp!(unsafe {
                    sys::esp_ble_gatts_register_callback(Some(sys::esp_hidd_gatts_event_handler))
                })?;
            }
            Transport::Classic => Self::prepare_classic(name)?,
        }
        let mut length = 0;
        // SAFETY: the function writes the length and returns immutable bytes that live as long as the program.
        let data = unsafe { sys::knob_usb_hid_report_descriptor(&mut length) };
        let mut map = sys::esp_hid_raw_report_map_t {
            data,
            len: u16::try_from(length)
                .map_err(|_| EspError::from_infallible::<ESP_ERR_INVALID_SIZE>())?,
        };
        let config = sys::esp_hid_device_config_t {
            vendor_id: VENDOR,
            product_id: PRODUCT,
            version: RELEASE,
            device_name: name.as_ptr(),
            manufacturer_name: MANUFACTURER.as_ptr(),
            serial_number: SERIAL.as_ptr(),
            report_maps: &raw mut map,
            report_maps_len: 1,
        };
        let mut device = ptr::null_mut();
        // SAFETY: `config`, `map`, and `device` are valid for the call, and the component copies the strings and the map.
        esp!(unsafe {
            sys::esp_hidd_dev_init(&config, transport.native(), Some(record), &mut device)
        })?;
        NonNull::new(device)
            .map(|device| Self { device, transport })
            .ok_or_else(EspError::from_infallible::<ESP_ERR_INVALID_STATE>)
    }

    fn prepare_classic(name: &CStr) -> Result<(), EspError> {
        let mut capability = sys::ESP_BT_IO_CAP_NONE as sys::esp_bt_io_cap_t;
        // SAFETY: the host copies the one byte of `capability` before the call returns.
        esp!(unsafe {
            sys::esp_bt_gap_set_security_param(
                sys::esp_bt_sp_param_t_ESP_BT_SP_IOCAP_MODE,
                (&raw mut capability).cast(),
                size_of::<sys::esp_bt_io_cap_t>() as u8,
            )
        })?;
        // SAFETY: the host copies the terminated name before the call returns.
        esp!(unsafe { sys::esp_bt_gap_set_device_name(name.as_ptr()) })?;
        let mut class = sys::esp_bt_cod_t::default();
        class.set_major(sys::esp_bt_cod_major_dev_t_ESP_BT_COD_MAJOR_DEV_PERIPHERAL);
        class.set_minor(KEYBOARD_MINOR_CLASS);
        // SAFETY: the host takes the class of device by value.
        esp!(unsafe {
            sys::esp_bt_gap_set_cod(class, sys::esp_bt_cod_mode_t_ESP_BT_SET_COD_MAJOR_MINOR)
        })
    }

    #[must_use]
    pub const fn transport(&self) -> Transport {
        self.transport
    }

    /// Takes the profile events that arrived since the previous call.
    #[must_use]
    pub fn events(&self) -> Events {
        Events(PENDING.swap(0, Ordering::AcqRel))
    }

    #[must_use]
    pub fn connected(&self) -> bool {
        // SAFETY: the handle stays valid, because this type never stops the profile.
        unsafe { sys::esp_hidd_dev_connected(self.device.as_ptr()) }
    }

    /// Lets Classic Bluetooth hosts find and connect to the device, or hides it.
    ///
    /// # Errors
    ///
    /// Returns the framework's error when the host rejects the scan mode.
    pub fn set_discoverable(&self, discoverable: bool) -> Result<(), EspError> {
        let (connection, discovery) = if discoverable {
            (
                sys::esp_bt_connection_mode_t_ESP_BT_CONNECTABLE,
                sys::esp_bt_discovery_mode_t_ESP_BT_GENERAL_DISCOVERABLE,
            )
        } else {
            (
                sys::esp_bt_connection_mode_t_ESP_BT_NON_CONNECTABLE,
                sys::esp_bt_discovery_mode_t_ESP_BT_NON_DISCOVERABLE,
            )
        };
        // SAFETY: the host takes both modes by value.
        esp!(unsafe { sys::esp_bt_gap_set_scan_mode(connection, discovery) })
    }

    /// Sends one consumer control report to the connected host.
    ///
    /// # Errors
    ///
    /// Returns the framework's error when no host is connected or the report is unknown.
    pub fn consumer(&self, usage: ConsumerUsage) -> Result<(), EspError> {
        let mut report = usage.bytes();
        // SAFETY: the handle stays valid, and the component copies the report bytes during the call.
        esp!(unsafe {
            sys::esp_hidd_dev_input_set(
                self.device.as_ptr(),
                0,
                usize::from(ConsumerUsage::REPORT),
                report.as_mut_ptr(),
                report.len(),
            )
        })
    }
}

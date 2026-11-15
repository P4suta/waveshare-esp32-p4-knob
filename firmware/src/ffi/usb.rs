#![expect(
    unsafe_code,
    reason = "the USB component exposes its device port through C alone"
)]

use device_core::hid::{Payload, REPORT_DESCRIPTOR, Report};
use esp_idf_svc::sys::{self, EspError, esp};

const _: () = {
    assert!(sys::KNOB_USB_HID_REPORT_BYTES as usize == REPORT_DESCRIPTOR.len());
    assert!(sys::KNOB_USB_REPORT_CAPACITY as usize >= Payload::CAPACITY);
};

/// The composite USB device on the high-speed port.
#[derive(Debug)]
pub struct UsbDevice(());

impl UsbDevice {
    /// Starts the device port and its task with the core's report descriptor.
    ///
    /// # Errors
    ///
    /// Returns the component's error when the transceiver, the stack, or the task fails to start.
    pub fn start() -> Result<Self, EspError> {
        // SAFETY: the descriptor is a static that outlives the port, and the component reads it alone.
        esp!(unsafe { sys::knob_usb_start(REPORT_DESCRIPTOR.as_ptr(), REPORT_DESCRIPTOR.len()) })?;
        Ok(Self(()))
    }

    #[must_use]
    pub fn mounted(&self) -> bool {
        // SAFETY: the function reads the device state and takes no arguments.
        unsafe { sys::knob_usb_mounted() }
    }

    /// Queues one input report and returns false when the queue is full.
    #[must_use]
    pub fn report(&self, report: Report) -> bool {
        let payload = report.payload();
        let bytes = payload.as_bytes();
        let Ok(length) = u8::try_from(bytes.len()) else {
            return false;
        };
        // SAFETY: `bytes` stays valid during the call, and the component copies it.
        unsafe { sys::knob_usb_hid_report(report.id() as u8, bytes.as_ptr(), length) }
    }
}

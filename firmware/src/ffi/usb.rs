#![expect(
    unsafe_code,
    reason = "the USB component exposes its device port through C alone"
)]

use crate::report::ConsumerUsage;
use esp_idf_svc::sys::{self, EspError, esp};

const _: () = assert!(sys::KNOB_USB_REPORT_CONSUMER == ConsumerUsage::REPORT as u32);

/// The composite USB device on the high-speed port.
#[derive(Debug)]
pub struct UsbDevice(());

impl UsbDevice {
    /// Starts the device port and its task.
    ///
    /// # Errors
    ///
    /// Returns the component's error when the transceiver, the stack, or the task fails to start.
    pub fn start() -> Result<Self, EspError> {
        // SAFETY: the function takes no pointers and ignores a repeated start.
        esp!(unsafe { sys::knob_usb_start() })?;
        Ok(Self(()))
    }

    #[must_use]
    pub fn mounted(&self) -> bool {
        // SAFETY: the function reads the device state and takes no arguments.
        unsafe { sys::knob_usb_mounted() }
    }

    /// Queues one consumer control report and returns false when the queue is full.
    #[must_use]
    pub fn consumer(&self, usage: ConsumerUsage) -> bool {
        let report = usage.bytes();
        // SAFETY: `report` holds two valid bytes during the call, and the component copies them.
        unsafe {
            sys::knob_usb_hid_report(
                ConsumerUsage::REPORT,
                report.as_ptr(),
                ConsumerUsage::REPORT_BYTES as u8,
            )
        }
    }
}

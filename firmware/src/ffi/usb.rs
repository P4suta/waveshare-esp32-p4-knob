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

/// The counters of the USB port at one read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// The input reports that the host took.
    pub taken: u32,
    /// The times that the host left or suspended the bus.
    pub downs: u32,
    /// The input reports that the bus failed to deliver.
    pub failed: u32,
}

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

    /// Reports whether a host has configured the device and the bus runs without a suspend.
    #[must_use]
    pub fn ready(&self) -> bool {
        // SAFETY: the function reads the device state and takes no arguments.
        unsafe { sys::knob_usb_ready() }
    }

    /// The counters of the port, which the link rules of the board crate read.
    #[must_use]
    pub fn counts(&self) -> Counts {
        Counts {
            // SAFETY: the function reads one atomic counter and takes no arguments.
            taken: unsafe { sys::knob_usb_taken() },
            // SAFETY: the function reads one atomic counter and takes no arguments.
            downs: unsafe { sys::knob_usb_downs() },
            // SAFETY: the function reads one atomic counter and takes no arguments.
            failed: unsafe { sys::knob_usb_failed() },
        }
    }

    /// Queues one input report and returns false when the queue is full.
    ///
    /// The report carries the count of downs that the caller read, and the port discards it unsent after a later down.
    #[must_use]
    pub fn report(&self, report: Report, downs: u32) -> bool {
        let payload = report.payload();
        let bytes = payload.as_bytes();
        let Ok(length) = u8::try_from(bytes.len()) else {
            return false;
        };
        // SAFETY: `bytes` stays valid during the call, and the component copies it.
        unsafe { sys::knob_usb_hid_report(report.id() as u8, bytes.as_ptr(), length, downs) }
    }
}

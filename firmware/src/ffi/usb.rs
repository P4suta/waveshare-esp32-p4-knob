#![expect(
    unsafe_code,
    reason = "the USB component exposes its device port through C alone"
)]

use device_core::{
    hid::{Payload, REPORT_DESCRIPTOR, Report},
    midi::Packets,
};
use esp_idf_svc::sys::{self, EspError, esp};

const _: () = {
    assert!(sys::KNOB_USB_HID_REPORT_BYTES as usize == REPORT_DESCRIPTOR.len());
    assert!(sys::KNOB_USB_REPORT_CAPACITY as usize >= Payload::CAPACITY);
    assert!(sys::KNOB_USB_MIDI_PACKETS as usize == Packets::MOST);
};

/// The counters of the USB port at one read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// The input reports that the host took.
    pub taken: u32,
    /// The times that the host left, suspended, or configured the bus.
    pub downs: u32,
    /// The input reports that the bus failed to deliver.
    pub failed: u32,
}

/// The bytes of one chunk of the serial interface.
pub const SERIAL_CHUNK: usize = sys::KNOB_USB_SERIAL_CHUNK as usize;

/// The composite USB device on the high-speed port.
///
/// Each copy names the same started port, whose state the component keeps.
#[derive(Debug, Clone, Copy)]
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

    /// Abandons the report that the caller counts as lost, so its late outcome counts nowhere and a queued copy leaves no later than the device task takes it.
    ///
    /// The device task checks a report before it sends the report, so a report that the caller abandons between the two still reaches the host.
    pub fn abandon(&self) {
        // SAFETY: the function raises one atomic counter and takes no arguments.
        unsafe { sys::knob_usb_hid_abandon() }
    }

    /// Counts the instrument sets that found no host on the interface, no room in the queue, or no room for their first packet.
    #[must_use]
    pub fn midi_dropped(&self) -> u32 {
        // SAFETY: the function reads one atomic counter and takes no arguments.
        unsafe { sys::knob_usb_midi_failed() }
    }

    /// Queues the event packets of one transition for the instrument interface, every packet or none, and returns false when no host holds the interface or the port refuses them.
    ///
    /// The packets carry the count of downs that the caller read, and the port discards them unsent after a later down.
    #[must_use]
    pub fn midi(&self, packets: &[[u8; 4]], downs: u32) -> bool {
        // SAFETY: the rows of `packets` lie next to each other and stay valid during the call, and the component copies them.
        unsafe { sys::knob_usb_midi_send(packets.as_ptr().cast(), packets.len(), downs) }
    }

    /// Reports whether a program on the host holds the serial interface.
    #[must_use]
    pub fn serial_open(&self) -> bool {
        // SAFETY: the function reads one atomic flag and takes no arguments.
        unsafe { sys::knob_usb_serial_open() }
    }

    /// Counts the departures of the program from the serial interface.
    #[must_use]
    pub fn serial_departures(&self) -> u32 {
        // SAFETY: the function reads one atomic counter and takes no arguments.
        unsafe { sys::knob_usb_serial_departures() }
    }

    /// Takes the oldest chunk from the program with the count of departures at its arrival, or none without a chunk.
    #[must_use]
    pub fn serial_read(&self, chunk: &mut [u8; SERIAL_CHUNK]) -> Option<(usize, u32)> {
        let mut departures = 0;
        // SAFETY: both pointers stay valid during the call, and the component writes at most the length that it takes.
        let count = unsafe {
            sys::knob_usb_serial_read(chunk.as_mut_ptr(), chunk.len(), &raw mut departures)
        };
        (count > 0).then_some((count, departures))
    }

    /// Queues the bytes for the program that the count of departures names, and returns false when the port refuses them whole.
    #[must_use]
    pub fn serial_write(&self, bytes: &[u8], departures: u32) -> bool {
        // SAFETY: `bytes` stays valid during the call, and the component copies it.
        unsafe { sys::knob_usb_serial_write(bytes.as_ptr(), bytes.len(), departures) }
    }
}

use crate::ffi::usb::UsbDevice;
use core::future::pending;
use device_core::hid::Report;
use device_runtime::ports::{HidIo, LinkLost};
use embassy_time::Timer;
use p4knob_bsp::link::{Delivery, LinkWatch, Outcome};

/// The time between two reads of the port, which bounds the delay of a report and of a link change.
const POLL_MICROSECONDS: u64 = 500;

/// The host link over the USB port.
///
/// A link without a started port stays down.
pub struct UsbLink {
    device: Option<UsbDevice>,
    watch: LinkWatch,
}

impl UsbLink {
    #[must_use]
    pub const fn new(device: Option<UsbDevice>) -> Self {
        Self {
            device,
            watch: LinkWatch::new(),
        }
    }
}

impl HidIo for UsbLink {
    async fn changed(&mut self) -> bool {
        let Some(device) = &self.device else {
            return pending().await;
        };
        loop {
            if let Some(up) = self.watch.change(device.ready(), device.counts().downs) {
                return up;
            }
            Timer::after_micros(POLL_MICROSECONDS).await;
        }
    }

    async fn send(&mut self, report: Report) -> Result<(), LinkLost> {
        let Some(device) = &self.device else {
            return Err(LinkLost);
        };
        let start = device.counts();
        if !self.watch.up()
            || start.downs != self.watch.downs()
            || !device.report(report, start.downs)
        {
            self.watch.lose();
            return Err(LinkLost);
        }
        let delivery = Delivery::new(start.taken, start.downs, start.failed);
        loop {
            let now = device.counts();
            match delivery.outcome(now.taken, now.downs, now.failed) {
                Outcome::Taken => return Ok(()),
                Outcome::Lost => {
                    self.watch.lose();
                    return Err(LinkLost);
                }
                Outcome::Pending => Timer::after_micros(POLL_MICROSECONDS).await,
            }
        }
    }
}

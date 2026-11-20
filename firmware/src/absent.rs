//! The types that fill a port until later work adds its adapter, each named with that work in the peripheral registry.

use core::future::pending;
use device_core::hid::Report;
use device_runtime::ports::{HidIo, LinkLost};

/// The link of the radio before the wireless issues start the coprocessor.
///
/// The link never comes up, so the USB link carries every report.
pub struct RadioLink;

impl HidIo for RadioLink {
    async fn changed(&mut self) -> bool {
        pending().await
    }

    async fn send(&mut self, _report: Report) -> Result<(), LinkLost> {
        Err(LinkLost)
    }
}

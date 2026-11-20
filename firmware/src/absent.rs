//! The types that fill a port until later work adds its adapter, each named with that work in the peripheral registry.

use core::future::pending;
use device_core::{hid::Report, settings::RadioHost};
use device_runtime::ports::{BluetoothIo, HidIo, LinkLost};

/// The radio before the wireless issues start the coprocessor.
///
/// The link never comes up, so the USB link carries every report, and the wireless list offers no row `Bluetooth`.
pub struct NoRadio;

impl HidIo for NoRadio {
    async fn changed(&mut self) -> bool {
        pending().await
    }

    async fn send(&mut self, _report: Report) -> Result<(), LinkLost> {
        Err(LinkLost)
    }
}

impl BluetoothIo for NoRadio {
    fn present(&self) -> bool {
        false
    }

    fn choose(&mut self, _host: RadioHost) {}

    fn pair(&mut self) {}
}

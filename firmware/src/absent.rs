//! The types that fill a port until later work adds its adapter, each named with that work in the peripheral registry.

use core::future::pending;
use device_core::{hid::Report, settings::RadioHost};
use device_runtime::ports::{BluetoothIo, CredentialsStore, HidIo, LinkLost, StoreFault};

/// The radio before the wireless issues start the coprocessor.
///
/// The link never comes up, so the USB link carries every report, and the board offers no wireless row.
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

/// The store of the Wi-Fi credentials before the wireless issues add its adapter.
///
/// It has no storage, so each call faults, and the host hears a refusal of the store.
pub struct NoCredentialsStore;

impl CredentialsStore for NoCredentialsStore {
    fn keep(&mut self, _record: &[u8]) -> Result<(), StoreFault> {
        Err(StoreFault)
    }

    fn forget(&mut self) -> Result<(), StoreFault> {
        Err(StoreFault)
    }
}

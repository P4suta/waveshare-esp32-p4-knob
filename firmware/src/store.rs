use device_core::settings::RECORD_BYTES;
use device_runtime::ports::{SettingsStore, StoreFault};
use esp_idf_svc::nvs::{EspDefaultNvs, EspDefaultNvsPartition};

/// The namespace of the device entries in the storage partition.
const NAMESPACE: &str = "knob";
/// The entry that holds the bytes of one settings record.
const SETTINGS: &str = "settings";

/// The settings record in the non-volatile storage partition of the framework.
///
/// A store whose partition failed to open counts each load and save as failed.
pub struct NvsStore {
    entries: Option<EspDefaultNvs>,
}

impl NvsStore {
    /// Opens the namespace of the device in the default partition.
    #[must_use]
    pub fn open(partition: Option<EspDefaultNvsPartition>) -> Self {
        let entries = partition.and_then(|partition| {
            EspDefaultNvs::new(partition, NAMESPACE, true)
                .inspect_err(|error| log::warn!("settings store failed to open: {error}"))
                .ok()
        });
        Self { entries }
    }

    /// Reports whether the namespace opened.
    #[must_use]
    pub const fn opened(&self) -> bool {
        self.entries.is_some()
    }
}

impl SettingsStore for NvsStore {
    fn load(&mut self, record: &mut [u8; RECORD_BYTES]) -> Result<(), StoreFault> {
        let entries = self.entries.as_ref().ok_or(StoreFault)?;
        match entries.get_blob(SETTINGS, record) {
            Ok(Some(stored)) if stored.len() == RECORD_BYTES => Ok(()),
            Ok(Some(_) | None) => Err(StoreFault),
            Err(error) => {
                log::warn!("settings store gave no record: {error}");
                Err(StoreFault)
            }
        }
    }

    fn save(&mut self, record: &[u8; RECORD_BYTES]) -> Result<(), StoreFault> {
        let entries = self.entries.as_ref().ok_or(StoreFault)?;
        entries.set_blob(SETTINGS, record).map_err(|error| {
            log::warn!("settings store took no record: {error}");
            StoreFault
        })
    }
}

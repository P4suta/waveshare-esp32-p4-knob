use device_core::settings::RECORD_BYTES;
use device_runtime::ports::{ProfileStore, SettingsStore, StoreFault};
use esp_idf_svc::nvs::{EspDefaultNvs, EspDefaultNvsPartition};

/// The namespace of the device entries in the storage partition.
const NAMESPACE: &str = "knob";
/// The entry that holds the bytes of one settings record.
const SETTINGS: &str = "settings";
/// The entries that hold the profile record of each slot.
const PROFILES: [&str; 4] = ["profile0", "profile1", "profile2", "profile3"];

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

/// The profile records of the slots in the non-volatile storage partition of the framework.
///
/// A store whose partition failed to open counts each load and save as failed.
pub struct NvsProfiles {
    entries: Option<EspDefaultNvs>,
}

impl NvsProfiles {
    /// Opens the namespace of the device in the default partition.
    #[must_use]
    pub fn open(partition: Option<EspDefaultNvsPartition>) -> Self {
        let entries = partition.and_then(|partition| {
            EspDefaultNvs::new(partition, NAMESPACE, true)
                .inspect_err(|error| log::warn!("profile store failed to open: {error}"))
                .ok()
        });
        Self { entries }
    }
}

impl ProfileStore for NvsProfiles {
    fn load(&mut self, slot: u8, record: &mut [u8]) -> Result<usize, StoreFault> {
        let entries = self.entries.as_ref().ok_or(StoreFault)?;
        let key = PROFILES.get(usize::from(slot)).ok_or(StoreFault)?;
        match entries.get_blob(key, record) {
            Ok(Some(stored)) => Ok(stored.len()),
            Ok(None) => Err(StoreFault),
            Err(error) => {
                log::warn!("profile store gave no record for slot {slot}: {error}");
                Err(StoreFault)
            }
        }
    }

    fn save(&mut self, slot: u8, record: &[u8]) -> Result<(), StoreFault> {
        let entries = self.entries.as_ref().ok_or(StoreFault)?;
        let key = PROFILES.get(usize::from(slot)).ok_or(StoreFault)?;
        entries.set_blob(key, record).map_err(|error| {
            log::warn!("profile store took no record for slot {slot}: {error}");
            StoreFault
        })
    }
}

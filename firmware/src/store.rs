use device_core::{
    radio::{self, Hosts},
    settings::RECORD_BYTES,
};
use device_runtime::ports::{
    BrokerStore, CredentialsStore, ProfileStore, SettingsStore, StoreFault,
};
use esp_idf_svc::nvs::{EspDefaultNvs, EspDefaultNvsPartition};

/// The namespace of the device entries in the storage partition.
const NAMESPACE: &str = "knob";
/// The entry that holds the bytes of one settings record.
const SETTINGS: &str = "settings";
/// The entries that hold the profile record of each slot.
const PROFILES: [&str; 4] = ["profile0", "profile1", "profile2", "profile3"];
/// The entry that holds the credentials record of one Wi-Fi network.
const CREDENTIALS: &str = "credentials";
/// The entry that holds the record of the radio hosts.
const RADIO_HOSTS: &str = "radio_hosts";
/// The entry that holds the record of the broker for Home Assistant.
const BROKER: &str = "broker";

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

/// The record of the radio hosts in the non-volatile storage partition of the framework.
///
/// A store whose partition failed to open loads no hosts and takes no record.
pub struct NvsHosts {
    entries: Option<EspDefaultNvs>,
}

impl NvsHosts {
    /// Opens the namespace of the device in the default partition.
    #[must_use]
    pub fn open(partition: Option<EspDefaultNvsPartition>) -> Self {
        let entries = partition.and_then(|partition| {
            EspDefaultNvs::new(partition, NAMESPACE, true)
                .inspect_err(|error| log::warn!("radio host store failed to open: {error}"))
                .ok()
        });
        Self { entries }
    }

    /// Reads the hosts, or none for a missing entry or a record that the decoder of the core refuses.
    #[must_use]
    pub fn load(&mut self) -> Option<Hosts> {
        let entries = self.entries.as_ref()?;
        let mut record = [0; radio::RECORD_CAPACITY];
        match entries.get_blob(RADIO_HOSTS, &mut record) {
            Ok(Some(stored)) => radio::decode(stored)
                .inspect_err(|fault| {
                    log::warn!("radio host store holds no valid record: {fault:?}")
                })
                .ok(),
            Ok(None) => None,
            Err(error) => {
                log::warn!("radio host store gave no record: {error}");
                None
            }
        }
    }

    /// Writes the hosts.
    ///
    /// # Errors
    ///
    /// Returns an error when the partition failed to open or took no record.
    pub fn save(&mut self, hosts: &Hosts) -> Result<(), StoreFault> {
        let entries = self.entries.as_ref().ok_or(StoreFault)?;
        let mut record = [0; radio::RECORD_CAPACITY];
        let length = radio::encode(hosts, &mut record).map_err(|_| StoreFault)?;
        let bytes = record.get(..length).ok_or(StoreFault)?;
        entries.set_blob(RADIO_HOSTS, bytes).map_err(|error| {
            log::warn!("radio host store took no record: {error}");
            StoreFault
        })
    }
}

/// The credentials record of one Wi-Fi network in the non-volatile storage partition of the framework.
///
/// A store whose partition failed to open counts each keep and forget as failed.
/// Its logs name the error of the framework and never a byte of the record.
pub struct NvsCredentials {
    entries: Option<EspDefaultNvs>,
}

impl NvsCredentials {
    /// Opens the namespace of the device in the default partition.
    #[must_use]
    pub fn open(partition: Option<EspDefaultNvsPartition>) -> Self {
        let entries = partition.and_then(|partition| {
            EspDefaultNvs::new(partition, NAMESPACE, true)
                .inspect_err(|error| log::warn!("credentials store failed to open: {error}"))
                .ok()
        });
        Self { entries }
    }
}

impl CredentialsStore for NvsCredentials {
    /// Reads the entry, and a missing entry counts as no credentials.
    fn load(&self, record: &mut [u8]) -> Result<usize, StoreFault> {
        let entries = self.entries.as_ref().ok_or(StoreFault)?;
        match entries.get_blob(CREDENTIALS, record) {
            Ok(Some(stored)) => Ok(stored.len()),
            Ok(None) => Err(StoreFault),
            Err(error) => {
                log::warn!("credentials store gave no record: {error}");
                Err(StoreFault)
            }
        }
    }

    fn keep(&self, record: &[u8]) -> Result<(), StoreFault> {
        let entries = self.entries.as_ref().ok_or(StoreFault)?;
        entries.set_blob(CREDENTIALS, record).map_err(|error| {
            log::warn!("credentials store took no record: {error}");
            StoreFault
        })
    }

    /// Removes the entry, and a store without the entry has forgotten already.
    fn forget(&self) -> Result<(), StoreFault> {
        let entries = self.entries.as_ref().ok_or(StoreFault)?;
        entries.remove(CREDENTIALS).map(drop).map_err(|error| {
            log::warn!("credentials store kept its record: {error}");
            StoreFault
        })
    }
}

/// The record of the broker for Home Assistant in the non-volatile storage partition of the framework.
///
/// A store whose partition failed to open counts each keep and forget as failed.
/// Its logs name the error of the framework and never a byte of the record.
pub struct NvsBroker {
    entries: Option<EspDefaultNvs>,
}

impl NvsBroker {
    /// Opens the namespace of the device in the default partition.
    #[must_use]
    pub fn open(partition: Option<EspDefaultNvsPartition>) -> Self {
        let entries = partition.and_then(|partition| {
            EspDefaultNvs::new(partition, NAMESPACE, true)
                .inspect_err(|error| log::warn!("broker store failed to open: {error}"))
                .ok()
        });
        Self { entries }
    }
}

impl BrokerStore for NvsBroker {
    /// Reads the entry, and a missing entry counts as no broker.
    fn load(&self, record: &mut [u8]) -> Result<usize, StoreFault> {
        let entries = self.entries.as_ref().ok_or(StoreFault)?;
        match entries.get_blob(BROKER, record) {
            Ok(Some(stored)) => Ok(stored.len()),
            Ok(None) => Err(StoreFault),
            Err(error) => {
                log::warn!("broker store gave no record: {error}");
                Err(StoreFault)
            }
        }
    }

    fn keep(&self, record: &[u8]) -> Result<(), StoreFault> {
        let entries = self.entries.as_ref().ok_or(StoreFault)?;
        entries.set_blob(BROKER, record).map_err(|error| {
            log::warn!("broker store took no record: {error}");
            StoreFault
        })
    }

    /// Removes the entry, and a store without the entry has forgotten already.
    fn forget(&self) -> Result<(), StoreFault> {
        let entries = self.entries.as_ref().ok_or(StoreFault)?;
        entries.remove(BROKER).map(drop).map_err(|error| {
            log::warn!("broker store kept its record: {error}");
            StoreFault
        })
    }
}

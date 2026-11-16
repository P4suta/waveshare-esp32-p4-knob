use crate::ports::{SettingsStore, StoreFault};
use device_core::settings::{RECORD_BYTES, Settings, decode, encode};

/// Reads the stored settings, or none when the store gives no valid record.
pub fn load(store: &mut impl SettingsStore) -> Option<Settings> {
    let mut record = [0; RECORD_BYTES];
    store
        .load(&mut record)
        .ok()
        .and_then(|()| decode(&record).ok())
}

/// Writes the settings as one record.
///
/// # Errors
///
/// Returns a fault when the store takes no record.
pub fn save(store: &mut impl SettingsStore, settings: &Settings) -> Result<(), StoreFault> {
    let mut record = [0; RECORD_BYTES];
    encode(settings, &mut record).map_err(|_| StoreFault)?;
    store.save(&record)
}

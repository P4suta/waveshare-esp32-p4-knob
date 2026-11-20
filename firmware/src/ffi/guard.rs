#![expect(
    unsafe_code,
    reason = "the guard component writes the system timer counters through C alone"
)]
use esp_idf_svc::sys::{self, EspError, esp};

/// Proof that the guard of the system timer exists, which a spin of the motor needs.
#[derive(Debug)]
pub struct Guard(());

impl Guard {
    /// Creates the guard timer and its tail.
    ///
    /// # Errors
    ///
    /// Returns the component's error when the timer or its tail fails to start.
    pub fn start() -> Result<Self, EspError> {
        // SAFETY: the function creates the guard once, takes no arguments, and returns at once on a later call.
        esp!(unsafe { sys::knob_guard_init() })?;
        Ok(Self(()))
    }

    /// Starts the guard and cancels a pending stop, and reports whether the guard runs.
    #[must_use]
    pub fn hold(&self) -> bool {
        // SAFETY: the function takes the lock of the component and takes no arguments.
        unsafe { sys::knob_guard_hold() }
    }

    /// Stops the guard after its tail of 200 ms, unless a hold comes first.
    pub fn release(&self) {
        // SAFETY: the function arms the tail timer of the component and takes no arguments.
        unsafe { sys::knob_guard_release() }
    }
}

/// The times that the guard put a counter back since the start, which stays zero for a guard that never started.
#[must_use]
pub fn repairs() -> u32 {
    // SAFETY: the function reads one atomic counter of static storage, which holds zero before any start, and takes no arguments.
    unsafe { sys::knob_guard_repairs() }
}

use core::future::Future;
use device_core::{
    hid::Report,
    input::{keys::KeySample, knob::KnobSample},
    time::Micros,
};

/// The clock that stamps every sample and paces every wait.
pub trait Timebase {
    /// The time since the device started.
    fn now(&self) -> Micros;

    /// Completes once the clock reaches the instant.
    fn wait_until(&self, at: Micros) -> impl Future<Output = ()>;
}

/// The two knob switches behind the adapter that samples them.
///
/// The adapter stamps each sample when it takes it and queues it, so a late call loses no detent.
/// Dropping the returned future loses no sample.
pub trait KnobIo {
    /// Completes with the oldest queued sample.
    fn next(&mut self) -> impl Future<Output = KnobSample>;
}

/// The two side keys behind the adapter that samples them.
///
/// The adapter stamps and queues each sample as the knob adapter does.
/// Dropping the returned future loses no sample.
pub trait KeysIo {
    /// Completes with the oldest queued sample.
    fn next(&mut self) -> impl Future<Output = KeySample>;
}

/// The link dropped before the host took a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkLost;

/// One link that carries reports to a host.
///
/// The link starts without a host.
pub trait HidIo {
    /// Completes when the link changes and tells whether a host can take reports.
    ///
    /// Dropping the returned future loses no change.
    fn changed(&mut self) -> impl Future<Output = bool>;

    /// Sends one report and completes once the host took it.
    ///
    /// A link that can't deliver a report counts as lost, and [`HidIo::changed`] reports the loss next.
    ///
    /// # Errors
    ///
    /// Returns [`LinkLost`] when the link drops first, and such a report never completes later.
    fn send(&mut self, report: Report) -> impl Future<Output = Result<(), LinkLost>>;
}

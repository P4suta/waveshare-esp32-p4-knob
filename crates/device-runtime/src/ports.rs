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

/// The capacitive controller took no level or no bus transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControllerFault;

/// The capacitive controller behind its reset line and its bus address.
///
/// Each call returns after the level holds or the transfer ends, so the runtime owns every wait between two calls.
pub trait ControllerIo {
    /// Holds the controller in reset or lets it run.
    ///
    /// # Errors
    ///
    /// Returns a fault when the line takes no level.
    fn reset(&mut self, asserted: bool) -> Result<(), ControllerFault>;

    /// Writes the bytes in one bus transfer.
    ///
    /// # Errors
    ///
    /// Returns a fault when the controller takes no transfer.
    fn write(&mut self, bytes: &[u8]) -> Result<(), ControllerFault>;

    /// Reads the bytes in one bus transfer.
    ///
    /// # Errors
    ///
    /// Returns a fault when the controller gives no transfer.
    fn read(&mut self, bytes: &mut [u8]) -> Result<(), ControllerFault>;
}

/// The panel took no level, no command, or no frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelFault;

/// The panel behind its reset line, its command channel, and its pixel stream.
///
/// Each call returns after the level holds or the command ends, so the runtime owns every wait between two calls.
pub trait PanelIo {
    /// Holds the panel in reset or lets it run.
    ///
    /// # Errors
    ///
    /// Returns a fault when the line takes no level.
    fn reset(&mut self, asserted: bool) -> Result<(), PanelFault>;

    /// Sends one command with its parameter bytes.
    ///
    /// # Errors
    ///
    /// Returns a fault when the panel takes no command.
    fn write(&mut self, opcode: u8, parameters: &[u8]) -> Result<(), PanelFault>;

    /// Reads bytes with one command.
    ///
    /// # Errors
    ///
    /// Returns a fault when the panel gives no answer.
    fn read(&mut self, opcode: u8, bytes: &mut [u8]) -> Result<(), PanelFault>;

    /// Starts the pixel stream of the display link.
    ///
    /// # Errors
    ///
    /// Returns a fault when the link starts no stream.
    fn stream(&mut self) -> Result<(), PanelFault>;

    /// The frame that the next [`PanelIo::present`] shows.
    ///
    /// The frame holds two bytes per pixel in row order, with the low byte of each 16-bit pixel first.
    fn frame(&mut self) -> &mut [u8];

    /// Shows the frame and completes once the panel has taken it.
    ///
    /// # Errors
    ///
    /// Returns a fault when the panel takes no frame.
    fn present(&mut self) -> impl Future<Output = Result<(), PanelFault>>;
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

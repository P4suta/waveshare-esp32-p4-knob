use core::{
    future::{Future, pending, ready},
    sync::atomic::{AtomicU32, Ordering},
};
use device_core::{hid::Report, settings::RECORD_BYTES};
use device_runtime::ports::{
    ControllerFault, ControllerIo, Drive, HidIo, LinkLost, MotorIo, PanelFault, PanelIo,
    SettingsStore, StoreFault,
};
use esp_idf_svc::{
    hal::gpio::{Output, PinDriver},
    sys::EspError,
};

static PANEL_STARTS: AtomicU32 = AtomicU32::new(0);

/// Stands for the panel until its adapter exists.
///
/// Each start fails at its first step, so the display task starts again after its pause.
#[derive(Debug, Clone, Copy)]
pub struct NoPanel;

impl NoPanel {
    /// How often the display task began a start.
    #[must_use]
    pub fn starts() -> u32 {
        PANEL_STARTS.load(Ordering::Relaxed)
    }
}

impl PanelIo for NoPanel {
    fn reset(&mut self, _asserted: bool) -> Result<(), PanelFault> {
        PANEL_STARTS.fetch_add(1, Ordering::Relaxed);
        Err(PanelFault)
    }

    fn write(&mut self, _opcode: u8, _parameters: &[u8]) -> Result<(), PanelFault> {
        Err(PanelFault)
    }

    fn read(&mut self, _opcode: u8, _bytes: &mut [u8]) -> Result<(), PanelFault> {
        Err(PanelFault)
    }

    fn stream(&mut self) -> Result<(), PanelFault> {
        Err(PanelFault)
    }

    fn frame(&mut self) -> &mut [u8] {
        &mut []
    }

    fn present(&mut self) -> impl Future<Output = Result<(), PanelFault>> {
        ready(Err(PanelFault))
    }
}

/// Stands for the capacitive controller until its adapter exists, and faults at each call.
#[derive(Debug, Clone, Copy)]
pub struct NoController;

impl ControllerIo for NoController {
    fn reset(&mut self, _asserted: bool) -> Result<(), ControllerFault> {
        Err(ControllerFault)
    }

    fn write(&mut self, _bytes: &[u8]) -> Result<(), ControllerFault> {
        Err(ControllerFault)
    }

    fn read(&mut self, _bytes: &mut [u8]) -> Result<(), ControllerFault> {
        Err(ControllerFault)
    }
}

/// Stands for the settings store until its adapter exists, so the settings last until the restart.
#[derive(Debug, Clone, Copy)]
pub struct NoStore;

impl SettingsStore for NoStore {
    fn load(&mut self, _record: &mut [u8; RECORD_BYTES]) -> Result<(), StoreFault> {
        Err(StoreFault)
    }

    fn save(&mut self, _record: &[u8; RECORD_BYTES]) -> Result<(), StoreFault> {
        Err(StoreFault)
    }
}

/// Stands for the host link until its adapter exists, and never finds a host.
#[derive(Debug, Clone, Copy)]
pub struct NoLink;

impl HidIo for NoLink {
    fn changed(&mut self) -> impl Future<Output = bool> {
        pending()
    }

    fn send(&mut self, _report: Report) -> impl Future<Output = Result<(), LinkLost>> {
        ready(Err(LinkLost))
    }
}

/// Stands for the motor until its adapter exists.
///
/// Both inputs of the motor driver stay low, so the motor coasts and disturbs no timer.
pub struct NoMotor {
    _inputs: [PinDriver<'static, Output>; 2],
}

impl NoMotor {
    /// Takes both inputs of the motor driver and drives them low.
    ///
    /// # Errors
    ///
    /// Returns the framework's error when a pin takes no level.
    pub fn new(mut inputs: [PinDriver<'static, Output>; 2]) -> Result<Self, EspError> {
        for input in &mut inputs {
            input.set_low()?;
        }
        Ok(Self { _inputs: inputs })
    }
}

impl MotorIo for NoMotor {
    fn drive(&mut self, _drive: Drive) {}
}

use core::{
    future::{Future, ready},
    sync::atomic::{AtomicU32, Ordering},
};
use device_runtime::ports::{PanelFault, PanelIo};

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

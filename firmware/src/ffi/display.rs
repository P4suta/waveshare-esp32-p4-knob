#![expect(
    unsafe_code,
    reason = "the framework starts the pixel panel of the display link through C alone"
)]

use esp_idf_svc::{
    hal::lcd::{LcdDriver, WithDpiPanel},
    sys::{self, EspError, esp},
};

/// Starts the transfer, the video mode, and the pixel output of the bridge of a created pixel panel.
///
/// The publisher driver runs this init after its commands, and the hardware layer offers it for a control panel alone.
///
/// # Errors
///
/// Returns the fault of the framework when the panel doesn't start.
pub fn start_stream(driver: &LcdDriver<'static, WithDpiPanel>) -> Result<(), EspError> {
    // SAFETY: the driver owns a live pixel panel in its streaming state, and the init reads only that panel and its bus.
    esp!(unsafe { sys::esp_lcd_panel_init(driver.panel_handle()) })
}

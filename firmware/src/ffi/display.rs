#![expect(
    unsafe_code,
    reason = "the framework starts the pixel panel of the display link and runs the steps of a restart through C alone"
)]

use esp_idf_svc::{
    hal::lcd::{LcdDriver, WithDpiPanel},
    sys::{self, EspError, esp},
};
use p4knob_bsp::pins::{PANEL_IN_RESET, PANEL_RESET};

/// The hold of the reset line, which outlasts the shortest reset pulse of the panel many times.
const RESET_HOLD_MICROSECONDS: u32 = 1000;

/// Holds the panel in reset, so a restart meets a dark panel in place of a stream that stops mid-frame.
///
/// The framework calls this handler from the restarting task before it stops the other core.
extern "C" fn hold_panel_in_reset() {
    // SAFETY: the board drives the reset wire as an output from its start, and a level write touches no other state.
    unsafe {
        sys::gpio_set_level(
            i32::from(PANEL_RESET.pin.number()),
            u32::from(PANEL_IN_RESET.is_high()),
        );
    }
    // SAFETY: the read-only memory delay spins on the clock of the calling core alone.
    unsafe { sys::esp_rom_delay_us(RESET_HOLD_MICROSECONDS) };
}

/// Registers the reset of the panel as a step of each restart of the program.
///
/// # Errors
///
/// Returns the fault of the framework when it keeps no further restart step.
pub fn darken_at_restart() -> Result<(), EspError> {
    // SAFETY: the handler is a function of the program, which lives through each restart.
    esp!(unsafe { sys::esp_register_shutdown_handler(Some(hold_panel_in_reset)) })
}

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

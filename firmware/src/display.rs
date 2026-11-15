use esp_idf_svc::hal::lcd::{LcdConfig, PixelFormat, VideoTiming};

const PANEL_SIDE: u32 = 466;
const LANES: u8 = 1;
const LANE_MEGABITS: u32 = 480;
const PIXEL_MEGAHERTZ: u32 = 16;
/// Zero lets the framework choose the reference clock that the chip revision supports.
///
/// The driver crate's own default names a source that the revision 3 driver rejects by stopping the program.
const REFERENCE_CLOCK_BY_REVISION: u32 = 0;

/// The display link settings of the board's panel.
#[must_use]
pub fn link_config() -> LcdConfig {
    let timing = VideoTiming::new(PANEL_SIDE, PANEL_SIDE)
        .hsync_back_porch(32)
        .hsync_pulse_width(4)
        .hsync_front_porch(32)
        .vsync_back_porch(12)
        .vsync_pulse_width(4)
        .vsync_front_porch(18);
    LcdConfig::new(
        timing,
        LANES,
        LANE_MEGABITS,
        PIXEL_MEGAHERTZ,
        PixelFormat::Rgb565,
    )
    .phy_clk_src(REFERENCE_CLOCK_BY_REVISION)
}

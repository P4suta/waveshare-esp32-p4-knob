use esp_idf_svc::hal::lcd::{LcdConfig, PixelFormat, VideoTiming};
use p4knob_bsp::display::LINK;

/// The display link settings of the board's panel.
///
/// A reference clock source of zero lets the framework choose the source that the chip revision supports.
/// The driver crate's own default names a source that the revision 3 driver rejects by stopping the program.
#[must_use]
pub fn link_config() -> LcdConfig {
    let side = u32::from(LINK.side);
    let timing = VideoTiming::new(side, side)
        .hsync_back_porch(u32::from(LINK.horizontal.back_porch))
        .hsync_pulse_width(u32::from(LINK.horizontal.pulse))
        .hsync_front_porch(u32::from(LINK.horizontal.front_porch))
        .vsync_back_porch(u32::from(LINK.vertical.back_porch))
        .vsync_pulse_width(u32::from(LINK.vertical.pulse))
        .vsync_front_porch(u32::from(LINK.vertical.front_porch));
    LcdConfig::new(
        timing,
        LINK.lanes,
        u32::from(LINK.lane_megabits),
        u32::from(LINK.pixel_megahertz),
        PixelFormat::Rgb565,
    )
    .phy_clk_src(LINK.reference_clock_source)
}

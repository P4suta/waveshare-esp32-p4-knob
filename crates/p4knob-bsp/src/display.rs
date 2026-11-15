use device_core::layout::PANEL;

/// The blank time around the active pixels of one line or one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Blanking {
    pub back_porch: u16,
    pub pulse: u16,
    pub front_porch: u16,
}

impl Blanking {
    const fn total(self) -> u32 {
        self.back_porch as u32 + self.pulse as u32 + self.front_porch as u32
    }
}

/// The values of the display link to the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    /// The active pixels of one line and the active lines of one frame.
    pub side: u16,
    pub lanes: u8,
    pub lane_megabits: u16,
    pub pixel_megahertz: u16,
    pub horizontal: Blanking,
    pub vertical: Blanking,
    /// The reference clock source, where zero lets the framework choose by chip revision.
    pub reference_clock_source: u32,
    /// The regulator channel that supplies the link.
    pub regulator_channel: u8,
    pub regulator_millivolts: u16,
}

impl Link {
    /// The pixel clocks of one line, with its blank time.
    #[must_use]
    pub const fn line_clocks(self) -> u32 {
        self.side as u32 + self.horizontal.total()
    }

    /// The lines of one frame, with its blank time.
    #[must_use]
    pub const fn frame_lines(self) -> u32 {
        self.side as u32 + self.vertical.total()
    }

    /// The frames of one second in thousandths of a frame.
    #[must_use]
    pub const fn millihertz(self) -> u32 {
        let clocks_per_frame = self.line_clocks() as u64 * self.frame_lines() as u64;
        (self.pixel_megahertz as u64 * 1_000_000_000 / clocks_per_frame) as u32
    }
}

/// The link of this board.
pub const LINK: Link = Link {
    side: PANEL.diameter,
    lanes: 1,
    lane_megabits: 480,
    pixel_megahertz: 16,
    horizontal: Blanking {
        back_porch: 32,
        pulse: 4,
        front_porch: 32,
    },
    vertical: Blanking {
        back_porch: 12,
        pulse: 4,
        front_porch: 18,
    },
    reference_clock_source: 0,
    regulator_channel: 3,
    regulator_millivolts: 2_500,
};

use device_core::{layout::PANEL, time::Micros};

/// The longest wait for the copy of a frame into the buffer of the display link, after which the present faults.
///
/// A copy of one frame takes a few milliseconds, so a copy that outlasts the limit has stopped.
pub const COPY_LIMIT_US: u64 = 100_000;

/// What became of the copy of a frame at one look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copied {
    /// The copy runs within its limit.
    Running,
    /// No copy runs, so the frame may change and a copy may start.
    Done,
    /// A copy outlasted its limit and still holds the frame.
    Stuck,
}

/// The copy of a frame into the buffer of the display link, which a copy past its limit keeps until its late end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameCopy {
    Idle,
    /// A copy started at this instant.
    Running(Micros),
    /// A copy outlasted its limit, so the frame stays out of reach until its end.
    Stuck,
}

impl FrameCopy {
    /// Takes the start of a copy at this instant.
    pub const fn start(&mut self, at: Micros) {
        *self = Self::Running(at);
    }

    /// Takes one look at the copy at this instant, given whether it ended since the last look.
    pub const fn look(&mut self, ended: bool, now: Micros) -> Copied {
        match *self {
            Self::Idle => Copied::Done,
            Self::Running(_) | Self::Stuck if ended => {
                *self = Self::Idle;
                Copied::Done
            }
            Self::Running(at) if now.forward_since(at) < COPY_LIMIT_US => Copied::Running,
            Self::Running(_) | Self::Stuck => {
                *self = Self::Stuck;
                Copied::Stuck
            }
        }
    }
}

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

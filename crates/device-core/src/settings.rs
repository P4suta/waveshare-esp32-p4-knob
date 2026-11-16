use crate::{
    input::contact::{Panel, Point},
    record::{self, CHECKSUM_BYTES, HEADER_BYTES, RecordFault},
};

/// The first bytes of every settings record.
pub const MAGIC: [u8; 4] = *b"P4KS";
/// The layout that this code writes and reads.
pub const FORMAT: u8 = 1;
const BODY_BYTES: usize = 8;
/// The length of a settings record.
pub const RECORD_BYTES: usize = HEADER_BYTES + BODY_BYTES + CHECKSUM_BYTES;

/// A share of the panel's full brightness between 1 and 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Percent(u8);

impl Percent {
    const FULL: u8 = 100;
    /// The distance between two brightness values that the system list offers.
    const STEP: u8 = 20;

    #[must_use]
    pub const fn new(value: u8) -> Option<Self> {
        if value >= 1 && value <= Self::FULL {
            Some(Self(value))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }
}

/// How strongly the vibration motor ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Haptics {
    Off,
    Light,
    Medium,
    Strong,
}

/// The key positions that typed text assumes on the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardLayout {
    Us,
    Jis,
}

/// The clockwise quarter turns between the panel and the screen content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rotation {
    Upright,
    Quarter,
    Half,
    ThreeQuarter,
}

impl Rotation {
    /// The panel pixel that shows a content pixel under the rotation.
    ///
    /// A point off the square of the panel keeps its place, so it stays off the panel.
    #[must_use]
    pub const fn to_panel(self, content: Point, panel: Panel) -> Point {
        let Point { x, y } = content;
        if x >= panel.diameter || y >= panel.diameter {
            return content;
        }
        let last = panel.diameter - 1;
        match self {
            Self::Upright => content,
            Self::Quarter => Point { x: last - y, y: x },
            Self::Half => Point {
                x: last - x,
                y: last - y,
            },
            Self::ThreeQuarter => Point { x: y, y: last - x },
        }
    }

    /// The content pixel that a panel pixel shows under the rotation.
    ///
    /// A point off the square of the panel keeps its place, so it stays off the panel.
    #[must_use]
    pub const fn to_content(self, shown: Point, panel: Panel) -> Point {
        self.reverse().to_panel(shown, panel)
    }

    /// The rotation that turns the content back.
    const fn reverse(self) -> Self {
        match self {
            Self::Upright => Self::Upright,
            Self::Quarter => Self::ThreeQuarter,
            Self::Half => Self::Half,
            Self::ThreeQuarter => Self::Quarter,
        }
    }
}

/// The device settings that outlive a restart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    brightness: Percent,
    dim_after_s: u16,
    sleep_after_s: u16,
    haptics: Haptics,
    layout: KeyboardLayout,
    rotation: Rotation,
}

impl Settings {
    /// The shortest time without input before the panel dims or turns off.
    pub const SHORTEST_IDLE_S: u16 = 5;
    pub const DEFAULT: Self = Self {
        brightness: Percent(60),
        dim_after_s: 30,
        sleep_after_s: 120,
        haptics: Haptics::Medium,
        layout: KeyboardLayout::Us,
        rotation: Rotation::Upright,
    };

    /// Accepts timeouts where zero means never, the panel stays lit for five seconds or more, and it turns off later than it dims.
    #[must_use]
    pub const fn new(
        brightness: Percent,
        dim_after_s: u16,
        sleep_after_s: u16,
        haptics: Haptics,
        layout: KeyboardLayout,
        rotation: Rotation,
    ) -> Option<Self> {
        let dims = dim_after_s == 0 || dim_after_s >= Self::SHORTEST_IDLE_S;
        let sleeps = sleep_after_s == 0
            || (sleep_after_s >= Self::SHORTEST_IDLE_S && sleep_after_s > dim_after_s);
        if dims && sleeps {
            Some(Self {
                brightness,
                dim_after_s,
                sleep_after_s,
                haptics,
                layout,
                rotation,
            })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn brightness(self) -> Percent {
        self.brightness
    }

    /// The seconds without input before the panel dims, or zero for never.
    #[must_use]
    pub const fn dim_after_s(self) -> u16 {
        self.dim_after_s
    }

    /// The seconds without input before the panel turns off, or zero for never.
    #[must_use]
    pub const fn sleep_after_s(self) -> u16 {
        self.sleep_after_s
    }

    #[must_use]
    pub const fn haptics(self) -> Haptics {
        self.haptics
    }

    #[must_use]
    pub const fn layout(self) -> KeyboardLayout {
        self.layout
    }

    #[must_use]
    pub const fn rotation(self) -> Rotation {
        self.rotation
    }
}

/// One setting that the system list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Brightness,
    Haptics,
    Rotation,
}

impl Setting {
    /// The settings in the order of the system list.
    pub const ALL: [Self; 3] = [Self::Brightness, Self::Haptics, Self::Rotation];
    /// The most values that one setting offers.
    pub const MOST_CHOICES: u8 = 5;

    /// The name that the peripheral registry lists.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Brightness => "brightness",
            Self::Haptics => "haptics",
            Self::Rotation => "rotation",
        }
    }

    /// How many values the setting offers.
    #[must_use]
    pub const fn choices(self) -> u8 {
        match self {
            Self::Brightness => Percent::FULL / Percent::STEP,
            Self::Haptics | Self::Rotation => 4,
        }
    }

    /// The offered value nearest to the present one, and the higher one at an equal distance.
    #[must_use]
    pub const fn chosen(self, settings: Settings) -> u8 {
        match self {
            Self::Brightness => {
                let steps = (settings.brightness.0 + Percent::STEP / 2) / Percent::STEP;
                if steps == 0 { 0 } else { steps - 1 }
            }
            Self::Haptics => match settings.haptics {
                Haptics::Off => 0,
                Haptics::Light => 1,
                Haptics::Medium => 2,
                Haptics::Strong => 3,
            },
            Self::Rotation => match settings.rotation {
                Rotation::Upright => 0,
                Rotation::Quarter => 1,
                Rotation::Half => 2,
                Rotation::ThreeQuarter => 3,
            },
        }
    }

    /// Reports whether the highlight of its values applies before a key keeps it.
    ///
    /// A rotation waits for the key, so the screen never turns under the knob.
    #[must_use]
    pub const fn previews(self) -> bool {
        match self {
            Self::Brightness | Self::Haptics => true,
            Self::Rotation => false,
        }
    }

    /// The settings with the offered value at `choice`, and with the last value for a choice past it.
    #[must_use]
    pub const fn with(self, mut settings: Settings, choice: u8) -> Settings {
        let last = self.choices() - 1;
        let choice = if choice > last { last } else { choice };
        match self {
            Self::Brightness => settings.brightness = Percent((choice + 1) * Percent::STEP),
            Self::Haptics => {
                settings.haptics = match choice {
                    0 => Haptics::Off,
                    1 => Haptics::Light,
                    2 => Haptics::Medium,
                    _ => Haptics::Strong,
                };
            }
            Self::Rotation => {
                settings.rotation = match choice {
                    0 => Rotation::Upright,
                    1 => Rotation::Quarter,
                    2 => Rotation::Half,
                    _ => Rotation::ThreeQuarter,
                };
            }
        }
        settings
    }
}

/// Writes the settings as one record and returns its length.
///
/// # Errors
///
/// Returns [`RecordFault::Room`] when the output is shorter than the record.
pub fn encode(settings: &Settings, out: &mut [u8]) -> Result<usize, RecordFault> {
    record::write(out, MAGIC, FORMAT, |writer| {
        writer.byte(settings.brightness.value());
        writer.bytes(&settings.dim_after_s.to_le_bytes());
        writer.bytes(&settings.sleep_after_s.to_le_bytes());
        writer.bytes(&[
            match settings.haptics {
                Haptics::Off => 0,
                Haptics::Light => 1,
                Haptics::Medium => 2,
                Haptics::Strong => 3,
            },
            match settings.layout {
                KeyboardLayout::Us => 0,
                KeyboardLayout::Jis => 1,
            },
            match settings.rotation {
                Rotation::Upright => 0,
                Rotation::Quarter => 1,
                Rotation::Half => 2,
                Rotation::ThreeQuarter => 3,
            },
        ]);
    })
}

/// Reads one settings record and checks every field.
///
/// # Errors
///
/// Returns the first fault of the envelope, then of the fields in record order, then of the timeouts together.
pub fn decode(bytes: &[u8]) -> Result<Settings, RecordFault> {
    let mut reader = record::open(bytes, MAGIC, FORMAT)?;
    let brightness = Percent::new(reader.byte()?).ok_or(RecordFault::Usage)?;
    let dim_after_s = u16::from_le_bytes([reader.byte()?, reader.byte()?]);
    let sleep_after_s = u16::from_le_bytes([reader.byte()?, reader.byte()?]);
    let haptics = match reader.byte()? {
        0 => Haptics::Off,
        1 => Haptics::Light,
        2 => Haptics::Medium,
        3 => Haptics::Strong,
        tag => return Err(RecordFault::Tag(tag)),
    };
    let layout = match reader.byte()? {
        0 => KeyboardLayout::Us,
        1 => KeyboardLayout::Jis,
        tag => return Err(RecordFault::Tag(tag)),
    };
    let rotation = match reader.byte()? {
        0 => Rotation::Upright,
        1 => Rotation::Quarter,
        2 => Rotation::Half,
        3 => Rotation::ThreeQuarter,
        tag => return Err(RecordFault::Tag(tag)),
    };
    reader.finish()?;
    Settings::new(
        brightness,
        dim_after_s,
        sleep_after_s,
        haptics,
        layout,
        rotation,
    )
    .ok_or(RecordFault::Usage)
}

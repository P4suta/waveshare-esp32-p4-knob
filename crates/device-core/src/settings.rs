use crate::{
    input::contact::{Panel, Point},
    record::{self, CHECKSUM_BYTES, HEADER_BYTES, RecordFault},
    sound::Loudness,
    tools::{Alarm, MinuteOfDay},
};

/// The first bytes of every settings record.
pub const MAGIC: [u8; 4] = *b"P4KS";
/// The layout that this code writes and reads.
pub const FORMAT: u8 = 4;
const BODY_BYTES: usize = 13;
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

/// The loudness of the ticks of the speaker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Off,
    Soft,
    Medium,
    Loud,
}

impl Sound {
    /// The loudness of a tick, or none when the setting turns the ticks of the speaker off.
    #[must_use]
    pub const fn loudness(self) -> Option<Loudness> {
        match self {
            Self::Off => None,
            Self::Soft => Some(Loudness::Soft),
            Self::Medium => Some(Loudness::Medium),
            Self::Loud => Some(Loudness::Loud),
        }
    }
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

/// One of the three hosts that the radio keeps, which the Bluetooth list chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioHost {
    First,
    Second,
    Third,
}

impl RadioHost {
    /// Every host in the order of the values list.
    pub const ALL: [Self; 3] = [Self::First, Self::Second, Self::Third];

    /// The number that names the host, from 1.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
        }
    }
}

/// The list that holds a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    /// The display list, which the settings list opens.
    Display,
    /// The settings list.
    Settings,
    /// The Bluetooth list, which the wireless list opens.
    Bluetooth,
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
    alarm: Alarm,
    sound: Sound,
    radio_host: RadioHost,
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
        alarm: Alarm::DEFAULT,
        sound: Sound::Off,
        radio_host: RadioHost::First,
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
                alarm: Alarm::DEFAULT,
                sound: Sound::Off,
                radio_host: RadioHost::First,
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

    /// The set time of the alarm tool and whether it fires.
    #[must_use]
    pub const fn alarm(self) -> Alarm {
        self.alarm
    }

    /// The loudness of the ticks of the speaker.
    #[must_use]
    pub const fn sound(self) -> Sound {
        self.sound
    }

    /// The settings with another loudness of the ticks of the speaker.
    #[must_use]
    pub const fn with_sound(self, sound: Sound) -> Self {
        Self { sound, ..self }
    }

    /// The settings with another set time or armed flag of the alarm tool.
    #[must_use]
    pub const fn with_alarm(self, alarm: Alarm) -> Self {
        Self { alarm, ..self }
    }

    /// The host that the radio carries the reports to.
    #[must_use]
    pub const fn radio_host(self) -> RadioHost {
        self.radio_host
    }

    /// The settings with another host of the radio.
    #[must_use]
    pub const fn with_radio_host(self, radio_host: RadioHost) -> Self {
        Self { radio_host, ..self }
    }
}

/// One setting that a list of settings shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Brightness,
    /// The time without input before the panel dims.
    DimAfter,
    /// The time without input before the panel turns its pixels off.
    SleepAfter,
    Haptics,
    Sound,
    Rotation,
    /// The host of the radio.
    RadioHost,
}

impl Setting {
    /// Every setting.
    pub const ALL: [Self; 7] = [
        Self::Brightness,
        Self::DimAfter,
        Self::SleepAfter,
        Self::Haptics,
        Self::Sound,
        Self::Rotation,
        Self::RadioHost,
    ];
    /// The settings of the display list, in its order.
    pub const DISPLAY: [Self; 4] = [
        Self::Brightness,
        Self::DimAfter,
        Self::SleepAfter,
        Self::Rotation,
    ];
    /// The settings of the Bluetooth list, in its order.
    pub const BLUETOOTH: [Self; 1] = [Self::RadioHost];
    /// The most values that one setting offers.
    pub const MOST_CHOICES: u8 = 5;

    /// The name that the peripheral registry lists.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Brightness => "brightness",
            Self::DimAfter => "dim_after",
            Self::SleepAfter => "sleep_after",
            Self::Haptics => "haptics",
            Self::Sound => "sound",
            Self::Rotation => "rotation",
            Self::RadioHost => "radio_host",
        }
    }

    /// The list that holds the setting.
    #[must_use]
    pub const fn home(self) -> Home {
        match self {
            Self::Brightness | Self::DimAfter | Self::SleepAfter | Self::Rotation => Home::Display,
            Self::Haptics | Self::Sound => Home::Settings,
            Self::RadioHost => Home::Bluetooth,
        }
    }

    /// How many values the setting offers.
    #[must_use]
    pub const fn choices(self) -> u8 {
        match self {
            Self::Brightness => Percent::FULL / Percent::STEP,
            Self::DimAfter | Self::SleepAfter => 5,
            Self::Haptics | Self::Sound | Self::Rotation => 4,
            Self::RadioHost => 3,
        }
    }

    /// The seconds that a choice of a quiet time offers, with zero for never and for every other setting.
    ///
    /// Every time to dim is shorter than every time to turn off, so each pair of choices makes valid settings.
    #[must_use]
    pub const fn quiet_s(self, choice: u8) -> u16 {
        match (self, choice) {
            (Self::DimAfter, 1) => 10,
            (Self::DimAfter, 2) => 20,
            (Self::DimAfter, 3) => 30,
            (Self::DimAfter, 4..) => 45,
            (Self::SleepAfter, 1) => 60,
            (Self::SleepAfter, 2) => 120,
            (Self::SleepAfter, 3) => 300,
            (Self::SleepAfter, 4..) => 600,
            (Self::DimAfter | Self::SleepAfter, 0)
            | (
                Self::Brightness | Self::Haptics | Self::Sound | Self::Rotation | Self::RadioHost,
                _,
            ) => 0,
        }
    }

    /// The choice of a quiet time nearest to a time, the longer one at an equal distance, and never for zero alone.
    const fn nearest(self, value: u16) -> u8 {
        if value == 0 {
            return 0;
        }
        let mut best = 1;
        let mut choice = 2;
        while choice < self.choices() {
            if value.abs_diff(self.quiet_s(choice)) <= value.abs_diff(self.quiet_s(best)) {
                best = choice;
            }
            choice += 1;
        }
        best
    }

    /// The offered value nearest to the present one, and the higher one at an equal distance.
    #[must_use]
    pub const fn chosen(self, settings: Settings) -> u8 {
        match self {
            Self::Brightness => {
                let steps = (settings.brightness.0 + Percent::STEP / 2) / Percent::STEP;
                if steps == 0 { 0 } else { steps - 1 }
            }
            Self::DimAfter => self.nearest(settings.dim_after_s),
            Self::SleepAfter => self.nearest(settings.sleep_after_s),
            Self::Haptics => match settings.haptics {
                Haptics::Off => 0,
                Haptics::Light => 1,
                Haptics::Medium => 2,
                Haptics::Strong => 3,
            },
            Self::Sound => match settings.sound {
                Sound::Off => 0,
                Sound::Soft => 1,
                Sound::Medium => 2,
                Sound::Loud => 3,
            },
            Self::Rotation => match settings.rotation {
                Rotation::Upright => 0,
                Rotation::Quarter => 1,
                Rotation::Half => 2,
                Rotation::ThreeQuarter => 3,
            },
            Self::RadioHost => settings.radio_host.number() - 1,
        }
    }

    /// Reports whether the highlight of its values applies before a key keeps it.
    ///
    /// A rotation waits for the key, so the screen never turns under the knob, and a quiet time has nothing to preview.
    #[must_use]
    pub const fn previews(self) -> bool {
        match self {
            Self::Brightness | Self::Haptics | Self::Sound => true,
            Self::DimAfter | Self::SleepAfter | Self::Rotation | Self::RadioHost => false,
        }
    }

    /// The settings with the offered value at `choice`, and with the last value for a choice past it.
    #[must_use]
    pub const fn with(self, mut settings: Settings, choice: u8) -> Settings {
        let last = self.choices() - 1;
        let choice = if choice > last { last } else { choice };
        match self {
            Self::Brightness => settings.brightness = Percent((choice + 1) * Percent::STEP),
            Self::DimAfter => settings.dim_after_s = self.quiet_s(choice),
            Self::SleepAfter => settings.sleep_after_s = self.quiet_s(choice),
            Self::Haptics => {
                settings.haptics = match choice {
                    0 => Haptics::Off,
                    1 => Haptics::Light,
                    2 => Haptics::Medium,
                    _ => Haptics::Strong,
                };
            }
            Self::Sound => {
                settings.sound = match choice {
                    0 => Sound::Off,
                    1 => Sound::Soft,
                    2 => Sound::Medium,
                    _ => Sound::Loud,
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
            Self::RadioHost => {
                settings.radio_host = match choice {
                    0 => RadioHost::First,
                    1 => RadioHost::Second,
                    _ => RadioHost::Third,
                };
            }
        }
        settings
    }
}

// Each pair of offered quiet times makes valid settings, so a kept choice never breaks the record.
const _: () = {
    let mut dim = 0;
    while dim < Setting::DimAfter.choices() {
        let mut sleep = 0;
        while sleep < Setting::SleepAfter.choices() {
            assert!(
                Settings::new(
                    Settings::DEFAULT.brightness,
                    Setting::DimAfter.quiet_s(dim),
                    Setting::SleepAfter.quiet_s(sleep),
                    Settings::DEFAULT.haptics,
                    Settings::DEFAULT.layout,
                    Settings::DEFAULT.rotation,
                )
                .is_some()
            );
            sleep += 1;
        }
        dim += 1;
    }
};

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
        writer.bytes(&settings.alarm.at.value().to_le_bytes());
        writer.byte(u8::from(settings.alarm.armed));
        writer.byte(match settings.sound {
            Sound::Off => 0,
            Sound::Soft => 1,
            Sound::Medium => 2,
            Sound::Loud => 3,
        });
        writer.byte(settings.radio_host.number() - 1);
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
    let at = MinuteOfDay::new(u16::from_le_bytes([reader.byte()?, reader.byte()?]))
        .ok_or(RecordFault::Usage)?;
    let armed = match reader.byte()? {
        0 => false,
        1 => true,
        tag => return Err(RecordFault::Tag(tag)),
    };
    let sound = match reader.byte()? {
        0 => Sound::Off,
        1 => Sound::Soft,
        2 => Sound::Medium,
        3 => Sound::Loud,
        tag => return Err(RecordFault::Tag(tag)),
    };
    let radio_host = match reader.byte()? {
        0 => RadioHost::First,
        1 => RadioHost::Second,
        2 => RadioHost::Third,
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
    .map(|settings| {
        settings
            .with_alarm(Alarm { at, armed })
            .with_sound(sound)
            .with_radio_host(radio_host)
    })
    .ok_or(RecordFault::Usage)
}

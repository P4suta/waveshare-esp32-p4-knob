//! The screens of the device, each drawn from plain values.
//!
//! Every region that a contact can choose comes from the layouts of the core, so a screen draws what a contact hits.

use device_core::{
    binding::{Name, Profile},
    diagnostics::{
        Answer, AudioCounters, BusAnswers, CardAnswer, CodecPath, LinkCounters, MicrophoneReading,
        PeakLevel, ProgramReading, Sheet, TimeSync, UsbCounters, WifiReading,
    },
    host::{Dial, HostGauges},
    input::target::Target,
    layout::{self, GRID_CELLS, RING_CENTER, RING_SLOTS},
    link::Transport,
    mqtt::ClientPhase,
    power::{Battery, Charge},
    profile::SLOTS,
    settings::{Haptics, Rotation, Setting, Settings, Sound},
    system::{BluetoothRow, DeviceRow, SettingsRow, SystemRow, SystemRows, ToolRow, WirelessRow},
    tools::{Focus, MinuteOfDay, Phase, Readout, TimeOfDay, Tool},
    wifi::Station,
};

use crate::{
    canvas::{Canvas, Ink, SIDE},
    geometry::{Angle, Length, Position, Rectangle, Sweep},
    icon::{Icon, IconSize},
    text::{Align, TextStyle},
};

/// The column and the row where the four middle pixels of the panel meet.
const MIDDLE: i32 = SIDE as i32 / 2;
/// The thickness of an outline.
const STROKE: i32 = 2;
/// The corner radius of a key.
const KEY_CORNER: i32 = 20;
/// The space between the edge of a target and the words inside it.
const PADDING: i32 = 8;
const NAME_STYLES: [TextStyle; 3] = [TextStyle::Title, TextStyle::Body, TextStyle::Caption];
const ROW_STYLES: [TextStyle; 2] = [TextStyle::Body, TextStyle::Caption];
const SMALL_STYLES: [TextStyle; 1] = [TextStyle::Caption];

/// A share of a whole from 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Level(u8);

impl Level {
    pub const FULL: Self = Self(100);

    /// A percentage, held at 100.
    #[must_use]
    pub const fn percent(value: u8) -> Self {
        if value > Self::FULL.0 {
            Self::FULL
        } else {
            Self(value)
        }
    }

    #[must_use]
    pub const fn value(self) -> u8 {
        self.0
    }
}

/// An icon with the words that name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry<'a> {
    pub icon: Icon,
    pub label: &'a str,
}

/// The sides of a box target, or of the square around a disc target.
#[derive(Debug, Clone, Copy)]
struct Sides {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

impl Sides {
    fn of(target: Target) -> Self {
        match target {
            Target::Disc { center, radius } => Self {
                left: i32::from(center.x) - i32::from(radius),
                top: i32::from(center.y) - i32::from(radius),
                width: 2 * i32::from(radius) + 1,
                height: 2 * i32::from(radius) + 1,
            },
            Target::Box {
                left,
                top,
                width,
                height,
            } => Self {
                left: i32::from(left),
                top: i32::from(top),
                width: i32::from(width),
                height: i32::from(height),
            },
        }
    }

    const fn middle(self) -> Position {
        Position {
            x: Length::half_px(2 * self.left + self.width),
            y: Length::half_px(2 * self.top + self.height),
        }
    }

    const fn inset(self, by: i32) -> Self {
        Self {
            left: self.left + by,
            top: self.top + by,
            width: self.width - 2 * by,
            height: self.height - 2 * by,
        }
    }

    const fn rectangle(self) -> Rectangle {
        Rectangle {
            left: Length::px(self.left),
            top: Length::px(self.top),
            width: Length::px(self.width),
            height: Length::px(self.height),
        }
    }
}

impl Canvas<'_> {
    /// Paints the whole of a target, with corners of the given radius for a box.
    fn target(&mut self, target: Target, corner: i32, ink: Ink) {
        match target {
            Target::Disc { center, radius } => {
                self.disc(
                    Position::middle_of(center),
                    Length::px(i32::from(radius)),
                    ink,
                );
            }
            Target::Box { .. } => {
                self.rounded_rectangle(Sides::of(target).rectangle(), Length::px(corner), ink);
            }
        }
    }

    /// Paints the edge of a target.
    fn outline(&mut self, target: Target, corner: i32) {
        match target {
            Target::Disc { center, radius } => self.ring(
                Position::middle_of(center),
                Length::px(i32::from(radius)),
                Length::px(STROKE),
                Ink::White,
            ),
            Target::Box { .. } => {
                let sides = Sides::of(target);
                self.rounded_rectangle(sides.rectangle(), Length::px(corner), Ink::White);
                self.rounded_rectangle(
                    sides.inset(STROKE).rectangle(),
                    Length::px(corner - STROKE),
                    Ink::Black,
                );
            }
        }
    }
}

/// The active layer with its place among the layers and the level of what it turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayerView<'a> {
    pub layer: Entry<'a>,
    /// The index of the layer among the layers of its profile.
    pub index: u8,
    pub count: u8,
    /// The level that the host reports, when it reports one.
    pub level: Option<Level>,
    /// The link that carries the reports, or none while no host holds a link.
    pub carrier: Option<Transport>,
}

impl LayerView<'_> {
    const ICON: Position = Position::px(MIDDLE, 168);
    const NAME: Position = Position::px(MIDDLE, 300);
    const NAME_WIDTH: u16 = 360;
    const LEVEL: Position = Position::px(MIDDLE, 346);
    /// The words of the carrying link sit between the rim and the icon, where the circle is wider than 300 pixels.
    const CARRIER: Position = Position::px(MIDDLE, 78);
    const CARRIER_WIDTH: u16 = 240;

    /// The words that name the link that carries the reports.
    #[must_use]
    pub const fn carrier_words(carrier: Option<Transport>) -> &'static str {
        match carrier {
            Some(Transport::Usb) => "USB",
            Some(Transport::Radio) => "Bluetooth",
            None => "No host",
        }
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        canvas.text_within(
            &SMALL_STYLES,
            Self::carrier_words(self.carrier),
            Self::CARRIER,
            Align::Middle,
            Self::CARRIER_WIDTH,
            Ink::White,
        );
        canvas.icon(self.layer.icon, IconSize::Large, Self::ICON, Ink::White);
        canvas.text_within(
            &NAME_STYLES,
            self.layer.label,
            Self::NAME,
            Align::Middle,
            Self::NAME_WIDTH,
            Ink::White,
        );
        self.dots(canvas);
        if let Some(level) = self.level {
            rim(canvas, level);
            Self::digits(canvas, level);
        }
    }

    /// States the level as a percentage under the name.
    fn digits(canvas: &mut Canvas<'_>, level: Level) {
        let value = level.value();
        let characters = [
            (value >= 100).then_some('1'),
            (value >= 10).then(|| char::from(b'0' + value / 10 % 10)),
            Some(char::from(b'0' + value % 10)),
            Some('%'),
        ];
        canvas.line(
            TextStyle::Body,
            characters.into_iter().flatten(),
            Self::LEVEL,
            Align::Middle,
            Ink::White,
        );
    }

    /// Marks each layer with a ring and the active one with a disc.
    fn dots(&self, canvas: &mut Canvas<'_>) {
        let count = i32::from(self.count).min(Profile::LAYERS as i32);
        if count < 2 {
            return;
        }
        let active = i32::from(self.index).min(count - 1);
        marks(canvas, count, |dot| dot == active);
    }
}

/// The row of the marks under the words of a layer or a tool.
const DOTS_ROW: i32 = 384;
const DOT_RADIUS: i32 = 7;
const DOT_PITCH: i32 = 26;
const ARC_RADIUS: i32 = 230;
const ARC_THICKNESS: i32 = 16;
const ARC_START: Angle = Angle::degrees(225);
const ARC_DEGREES: i32 = 270;

/// Marks `count` places in a row with a disc on each place that `filled` names and a ring on the others.
fn marks(canvas: &mut Canvas<'_>, count: i32, filled: impl Fn(i32) -> bool) {
    for dot in 0..count {
        let center = Position {
            x: Length::half_px(2 * MIDDLE + DOT_PITCH * (2 * dot - (count - 1))),
            y: Length::px(DOTS_ROW),
        };
        let radius = Length::px(DOT_RADIUS);
        if filled(dot) {
            canvas.disc(center, radius, Ink::White);
        } else {
            canvas.ring(center, radius, Length::px(STROKE), Ink::White);
        }
    }
}

/// Draws a thin track along the rim and a thick arc over the share that the level covers.
fn rim(canvas: &mut Canvas<'_>, level: Level) {
    let whole = Sweep::degrees(ARC_DEGREES);
    let track = ARC_RADIUS - (ARC_THICKNESS - STROKE) / 2;
    canvas.arc(
        Position::CENTER,
        Length::px(track),
        Length::px(STROKE),
        ARC_START,
        whole,
        Ink::White,
    );
    let share = i32::from(whole.value()) * i32::from(level.value()) / i32::from(Level::FULL.0);
    canvas.arc(
        Position::CENTER,
        Length::px(ARC_RADIUS),
        Length::px(ARC_THICKNESS),
        ARC_START,
        Sweep::steps(share),
        Ink::White,
    );
}

/// Up to eight choices around the panel with the name of the chosen one in the middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingMenu<'a> {
    pub entries: &'a [Entry<'a>],
    pub chosen: usize,
}

impl RingMenu<'_> {
    const LABEL_WIDTH: u16 = 172;
    /// The rows from the middle of the panel down to the baseline of the label.
    const LABEL_DROP: i32 = 13;

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let places = layout::ring(self.entries.len());
        for (index, (entry, place)) in self.entries.iter().zip(places.iter().flatten()).enumerate()
        {
            let ink = if index == self.chosen {
                canvas.target(*place, 0, Ink::White);
                Ink::Black
            } else {
                canvas.outline(*place, 0);
                Ink::White
            };
            canvas.icon(entry.icon, IconSize::Small, Sides::of(*place).middle(), ink);
        }
        let shown = self.entries.len().min(RING_SLOTS);
        if let Some(entry) = self
            .entries
            .get(self.chosen)
            .filter(|_| self.chosen < shown)
        {
            canvas.outline(RING_CENTER, 0);
            let middle = Sides::of(RING_CENTER).middle();
            canvas.text_within(
                &ROW_STYLES,
                entry.label,
                Position {
                    x: middle.x,
                    y: Length::px(MIDDLE + Self::LABEL_DROP),
                },
                Align::Middle,
                Self::LABEL_WIDTH,
                Ink::White,
            );
        }
    }
}

/// One page of soft keys in two columns under its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyGrid<'a> {
    /// The name of the page.
    pub title: &'a str,
    /// The keys of the page in order, of which the grid shows five at most.
    pub keys: &'a [Entry<'a>],
    /// Whether the sixth cell shows the key that opens the next page.
    pub more: bool,
    /// The highlighted cell, counted from the first key to the sixth cell.
    pub chosen: usize,
}

impl KeyGrid<'_> {
    /// The rows from the top of a cell to the middle of its icon.
    const ICON_DROP: i32 = 30;
    /// The rows from the top of a cell to the baseline of its label.
    const LABEL_DROP: i32 = 84;
    /// The key of the sixth cell, which opens the next page.
    const MORE: Entry<'static> = Entry {
        icon: Icon::ArrowForward,
        label: "More",
    };

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        canvas.text_within(
            &SMALL_STYLES,
            self.title,
            ListView::TITLE,
            Align::Middle,
            ListView::TITLE_WIDTH,
            Ink::White,
        );
        let cells = layout::page(self.keys.len(), self.more);
        for (index, cell) in cells.iter().enumerate() {
            let Some(cell) = cell else {
                continue;
            };
            let key = if index + 1 < GRID_CELLS {
                self.keys.get(index).unwrap_or(&Self::MORE)
            } else {
                &Self::MORE
            };
            let ink = if index == self.chosen {
                canvas.target(*cell, KEY_CORNER, Ink::White);
                Ink::Black
            } else {
                canvas.outline(*cell, KEY_CORNER);
                Ink::White
            };
            let sides = Sides::of(*cell);
            let middle = sides.middle();
            canvas.icon(
                key.icon,
                IconSize::Small,
                Position {
                    x: middle.x,
                    y: Length::px(sides.top + Self::ICON_DROP),
                },
                ink,
            );
            canvas.text_within(
                &SMALL_STYLES,
                key.label,
                Position {
                    x: middle.x,
                    y: Length::px(sides.top + Self::LABEL_DROP),
                },
                Align::Middle,
                u16::try_from(sides.width - 2 * PADDING).unwrap_or(0),
                ink,
            );
        }
    }
}

/// One row of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row<'a> {
    pub entry: Entry<'a>,
    /// The present value, which the chosen row shows.
    pub value: &'a str,
}

/// A titled list that shows the chosen row between its neighbors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListView<'a> {
    pub title: &'a str,
    pub rows: &'a [Row<'a>],
    pub chosen: usize,
}

impl ListView<'_> {
    const TITLE: Position = Position::px(MIDDLE, 58);
    const TITLE_WIDTH: u16 = 220;
    /// The columns from the left of a row to the middle of its icon.
    const ICON_INSET: i32 = 52;
    /// The columns from the left of a row to the start of its label.
    const LABEL_INSET: i32 = 92;
    /// The columns from the end of a value to the right of its row.
    const VALUE_INSET: i32 = 30;
    /// The rows from the top of a row to its baseline.
    const BASELINE_DROP: i32 = 61;
    const VALUE_WIDTH: u16 = 150;
    /// The space between a label and a value.
    const SPACE: i32 = 12;

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        canvas.text_within(
            &SMALL_STYLES,
            self.title,
            Self::TITLE,
            Align::Middle,
            Self::TITLE_WIDTH,
            Ink::White,
        );
        let Some(last) = self.rows.len().checked_sub(1) else {
            return;
        };
        let chosen = self.chosen.min(last);
        let [above, middle, below] = layout::list(self.rows.len(), chosen);
        let row = |index: Option<usize>| index.and_then(|index| self.rows.get(index));
        if let (Some(place), Some(row)) = (above, row(chosen.checked_sub(1))) {
            Self::neighbor(canvas, place, row);
        }
        if let (Some(place), Some(row)) = (middle, row(Some(chosen))) {
            Self::chosen(canvas, place, row);
        }
        if let (Some(place), Some(row)) = (below, row(chosen.checked_add(1))) {
            Self::neighbor(canvas, place, row);
        }
    }

    fn label(canvas: &mut Canvas<'_>, sides: Sides, text: &str, width: i32, ink: Ink) {
        canvas.text_within(
            &ROW_STYLES,
            text,
            Position::px(
                sides.left + Self::LABEL_INSET,
                sides.top + Self::BASELINE_DROP,
            ),
            Align::Start,
            u16::try_from(width).unwrap_or(0),
            ink,
        );
    }

    fn icon(canvas: &mut Canvas<'_>, sides: Sides, icon: Icon, ink: Ink) {
        canvas.icon(
            icon,
            IconSize::Small,
            Position {
                x: Length::px(sides.left + Self::ICON_INSET),
                y: sides.middle().y,
            },
            ink,
        );
    }

    /// Draws a row beside the chosen one as an outline with its icon and its label.
    fn neighbor(canvas: &mut Canvas<'_>, place: Target, row: &Row<'_>) {
        let sides = Sides::of(place);
        canvas.outline(place, sides.height / 2);
        Self::icon(canvas, sides, row.entry.icon, Ink::White);
        let width = sides.width - Self::LABEL_INSET - Self::VALUE_INSET;
        Self::label(canvas, sides, row.entry.label, width, Ink::White);
    }

    /// Draws the chosen row as a filled shape with its icon, its label, and its value.
    fn chosen(canvas: &mut Canvas<'_>, place: Target, row: &Row<'_>) {
        let sides = Sides::of(place);
        canvas.target(place, sides.height / 2, Ink::White);
        Self::icon(canvas, sides, row.entry.icon, Ink::Black);
        let value_width = ROW_STYLES
            .iter()
            .map(|style| style.width(row.value))
            .find(|width| *width <= Self::VALUE_WIDTH)
            .unwrap_or(Self::VALUE_WIDTH);
        canvas.text_within(
            &ROW_STYLES,
            row.value,
            Position::px(
                sides.left + sides.width - Self::VALUE_INSET,
                sides.top + Self::BASELINE_DROP,
            ),
            Align::End,
            Self::VALUE_WIDTH,
            Ink::Black,
        );
        let width = sides.width
            - Self::LABEL_INSET
            - Self::VALUE_INSET
            - i32::from(value_width)
            - Self::SPACE;
        Self::label(canvas, sides, row.entry.label, width, Ink::Black);
    }
}

/// The system list of the groups that the profile gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemList<'a> {
    /// The rows that the profile gives the list, in their order.
    pub rows: &'a [SystemRow],
    pub chosen: SystemRow,
}

/// The settings list, whose chosen setting shows its present value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsList {
    pub chosen: SettingsRow,
    /// The settings in effect.
    pub settings: Settings,
}

/// The wireless list of the rows of the radio parts that the board holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WirelessList<'a> {
    /// The rows of the parts that the board holds, in their order.
    pub rows: &'a [WirelessRow],
    pub chosen: WirelessRow,
}

impl WirelessList<'_> {
    const TITLE: &'static str = "Wireless";

    /// The icon and the words that name a row of the wireless list.
    const fn entry(row: WirelessRow) -> Entry<'static> {
        match row {
            WirelessRow::Bluetooth => Entry {
                icon: Icon::Bluetooth,
                label: BluetoothList::TITLE,
            },
            WirelessRow::Wifi => page_entry(Sheet::Wifi),
        }
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let mut rows = WirelessRow::ALL.map(|listed| Row {
            entry: Self::entry(listed),
            value: "",
        });
        for (row, listed) in rows.iter_mut().zip(self.rows) {
            row.entry = Self::entry(*listed);
        }
        let count = self.rows.len().min(WirelessRow::ALL.len());
        let chosen = self
            .rows
            .iter()
            .position(|listed| *listed == self.chosen)
            .unwrap_or(0);
        ListView {
            title: Self::TITLE,
            rows: rows.get(..count).unwrap_or(&rows),
            chosen,
        }
        .draw(canvas);
    }
}

/// The Bluetooth list, whose chosen setting shows its present value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BluetoothList {
    pub chosen: BluetoothRow,
    /// The settings in effect.
    pub settings: Settings,
}

impl BluetoothList {
    const TITLE: &'static str = "Bluetooth";

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let words = BluetoothRow::ALL.map(|listed| match listed {
            BluetoothRow::Setting(setting) => Words::of(setting, self.settings),
            BluetoothRow::Pair => Words::Fixed(""),
        });
        let mut rows = [Row {
            entry: named(Setting::RadioHost),
            value: "",
        }; BluetoothRow::ALL.len()];
        for ((row, listed), words) in rows.iter_mut().zip(BluetoothRow::ALL).zip(&words) {
            *row = Row {
                entry: match listed {
                    BluetoothRow::Setting(setting) => named(setting),
                    BluetoothRow::Pair => Entry {
                        icon: Icon::Lock,
                        label: "Pair",
                    },
                },
                value: words.as_str(),
            };
        }
        let chosen = BluetoothRow::ALL
            .iter()
            .position(|listed| *listed == self.chosen)
            .unwrap_or(0);
        ListView {
            title: Self::TITLE,
            rows: &rows,
            chosen,
        }
        .draw(canvas);
    }
}

/// The device list, whose chosen battery row shows the percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceList {
    pub chosen: DeviceRow,
    /// The battery that the power manager states.
    pub battery: Battery,
}

/// The words that state one value of a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Words {
    Fixed(&'static str),
    /// Words built from digits, such as a percentage or a quiet time.
    Built {
        bytes: [u8; Self::LONGEST],
        length: usize,
    },
}

impl Words {
    /// The longest built words, which a quiet time of ten minutes or more takes.
    const LONGEST: usize = 6;

    fn built(characters: impl Iterator<Item = u8>) -> Self {
        let mut bytes = [0; Self::LONGEST];
        let mut length = 0;
        for (place, character) in bytes.iter_mut().zip(characters) {
            *place = character;
            length += 1;
        }
        Self::Built { bytes, length }
    }

    fn percent(value: u8) -> Self {
        let characters = [
            (value >= 100).then_some(b'1'),
            (value >= 10).then_some(b'0' + value / 10 % 10),
            Some(b'0' + value % 10),
            Some(b'%'),
        ];
        Self::built(characters.into_iter().flatten())
    }

    /// A quiet time: never for zero, seconds under a minute, and whole minutes from a minute.
    fn quiet(seconds: u16) -> Self {
        if seconds == 0 {
            return Self::Fixed("Never");
        }
        let (value, unit): (u16, &[u8]) = if seconds < 60 {
            (seconds, b" s")
        } else {
            (seconds / 60, b" min")
        };
        let digit = |value: u16| b'0' + u8::try_from(value % 10).unwrap_or(0);
        let digits = [(value >= 10).then(|| digit(value / 10)), Some(digit(value))];
        Self::built(digits.into_iter().flatten().chain(unit.iter().copied()))
    }

    /// The charge of a battery in percent, or dashes without a reading of a battery.
    fn battery(battery: Battery) -> Self {
        match battery {
            Battery::Present { level, .. } => Self::percent(level.percent()),
            Battery::Absent | Battery::Unread => Self::Fixed("--%"),
        }
    }

    /// The words for the value that the settings hold for one setting.
    fn of(setting: Setting, settings: Settings) -> Self {
        match setting {
            Setting::Brightness => Self::percent(settings.brightness().value()),
            Setting::DimAfter | Setting::SleepAfter => {
                Self::quiet(setting.quiet_s(setting.chosen(settings)))
            }
            Setting::Haptics => Self::Fixed(match settings.haptics() {
                Haptics::Off => "Off",
                Haptics::Light => "Light",
                Haptics::Medium => "Medium",
                Haptics::Strong => "Strong",
            }),
            Setting::Sound => Self::Fixed(match settings.sound() {
                Sound::Off => "Off",
                Sound::Soft => "Soft",
                Sound::Medium => "Medium",
                Sound::Loud => "Loud",
            }),
            Setting::Rotation => Self::Fixed(match settings.rotation() {
                Rotation::Upright => "0 deg",
                Rotation::Quarter => "90 deg",
                Rotation::Half => "180 deg",
                Rotation::ThreeQuarter => "270 deg",
            }),
            Setting::RadioHost => Self::built(
                b"Host "
                    .iter()
                    .copied()
                    .chain([b'0' + settings.radio_host().number()]),
            ),
        }
    }

    fn as_str(&self) -> &str {
        match self {
            Self::Fixed(text) => text,
            Self::Built { bytes, length } => bytes
                .get(..*length)
                .and_then(|bytes| core::str::from_utf8(bytes).ok())
                .unwrap_or(""),
        }
    }
}

/// The icon and the words that name a setting.
const fn named(setting: Setting) -> Entry<'static> {
    let (icon, label) = match setting {
        Setting::Brightness => (Icon::LightMode, "Brightness"),
        Setting::DimAfter => (Icon::Timer, "Dim after"),
        Setting::SleepAfter => (Icon::Bedtime, "Screen off"),
        Setting::Haptics => (Icon::Vibration, "Vibration"),
        Setting::Sound => (Icon::VolumeUp, "Sound"),
        Setting::Rotation => (Icon::ScreenRotation, "Rotation"),
        Setting::RadioHost => (Icon::Bluetooth, "Host"),
    };
    Entry { icon, label }
}

impl SystemList<'_> {
    const TITLE: &'static str = "System";

    /// The icon and the words that name a row of the system list.
    const fn entry(row: SystemRow) -> Entry<'static> {
        match row {
            SystemRow::Keys => Entry {
                icon: Icon::Apps,
                label: "Keys",
            },
            SystemRow::Settings => Entry {
                icon: Icon::Settings,
                label: SettingsList::TITLE,
            },
            SystemRow::Tools => Entry {
                icon: Icon::Build,
                label: ToolList::TITLE,
            },
            SystemRow::Device => Entry {
                icon: Icon::Info,
                label: DeviceList::TITLE,
            },
            SystemRow::Wireless => Entry {
                icon: Icon::Wifi,
                label: WirelessList::TITLE,
            },
        }
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let mut rows = [Row {
            entry: Self::entry(SystemRow::Keys),
            value: "",
        }; SystemRows::MOST];
        for (row, listed) in rows.iter_mut().zip(self.rows) {
            row.entry = Self::entry(*listed);
        }
        let count = self.rows.len().min(SystemRows::MOST);
        let chosen = self
            .rows
            .iter()
            .position(|listed| *listed == self.chosen)
            .unwrap_or(0);
        ListView {
            title: Self::TITLE,
            rows: rows.get(..count).unwrap_or(&rows),
            chosen,
        }
        .draw(canvas);
    }
}

impl SettingsList {
    const TITLE: &'static str = "Settings";

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let words = SettingsRow::ALL.map(|listed| match listed {
            SettingsRow::Display => Words::Fixed(""),
            SettingsRow::Setting(setting) => Words::of(setting, self.settings),
        });
        let mut rows = [Row {
            entry: named(Setting::Brightness),
            value: "",
        }; SettingsRow::ALL.len()];
        for ((row, listed), words) in rows.iter_mut().zip(SettingsRow::ALL).zip(&words) {
            *row = Row {
                entry: match listed {
                    SettingsRow::Display => Entry {
                        icon: Icon::DisplaySettings,
                        label: DisplayList::TITLE,
                    },
                    SettingsRow::Setting(setting) => named(setting),
                },
                value: words.as_str(),
            };
        }
        let chosen = SettingsRow::ALL
            .iter()
            .position(|listed| *listed == self.chosen)
            .unwrap_or(0);
        ListView {
            title: Self::TITLE,
            rows: &rows,
            chosen,
        }
        .draw(canvas);
    }
}

impl DeviceList {
    const TITLE: &'static str = "Device";

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let words = DeviceRow::ALL.map(|listed| match listed {
            DeviceRow::Battery => Words::battery(self.battery),
            DeviceRow::Diagnostics
            | DeviceRow::Audio
            | DeviceRow::Microphones
            | DeviceRow::Program => Words::Fixed(""),
        });
        let mut rows = [Row {
            entry: Entry {
                icon: Icon::BatteryFull,
                label: BatteryView::NAME,
            },
            value: "",
        }; DeviceRow::ALL.len()];
        for ((row, listed), words) in rows.iter_mut().zip(DeviceRow::ALL).zip(&words) {
            *row = Row {
                entry: match listed {
                    DeviceRow::Battery => Entry {
                        icon: Icon::BatteryFull,
                        label: BatteryView::NAME,
                    },
                    DeviceRow::Diagnostics => Entry {
                        icon: Icon::Check,
                        label: DiagnosticsList::TITLE,
                    },
                    DeviceRow::Audio => page_entry(Sheet::Audio),
                    DeviceRow::Microphones => page_entry(Sheet::Microphones),
                    DeviceRow::Program => page_entry(Sheet::Program),
                },
                value: words.as_str(),
            };
        }
        let chosen = DeviceRow::ALL
            .iter()
            .position(|listed| *listed == self.chosen)
            .unwrap_or(0);
        ListView {
            title: Self::TITLE,
            rows: &rows,
            chosen,
        }
        .draw(canvas);
    }
}

/// The display list, whose chosen row shows the present value of its setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayList {
    pub chosen: Setting,
    /// The settings in effect.
    pub settings: Settings,
}

impl DisplayList {
    const TITLE: &'static str = "Display";

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let words = Setting::DISPLAY.map(|setting| Words::of(setting, self.settings));
        let mut rows = Setting::DISPLAY.map(|setting| Row {
            entry: named(setting),
            value: "",
        });
        for (row, words) in rows.iter_mut().zip(&words) {
            row.value = words.as_str();
        }
        let chosen = Setting::DISPLAY
            .iter()
            .position(|setting| *setting == self.chosen)
            .unwrap_or(0);
        ListView {
            title: Self::TITLE,
            rows: &rows,
            chosen,
        }
        .draw(canvas);
    }
}

/// The values that one setting offers, with one of them highlighted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValueList {
    pub setting: Setting,
    pub chosen: u8,
}

impl ValueList {
    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let named = named(self.setting);
        let words: [Words; Setting::MOST_CHOICES as usize] = core::array::from_fn(|choice| {
            let choice = u8::try_from(choice).unwrap_or(u8::MAX);
            Words::of(self.setting, self.setting.with(Settings::DEFAULT, choice))
        });
        let mut rows = words.map(|_| Row {
            entry: named,
            value: "",
        });
        for (row, words) in rows.iter_mut().zip(&words) {
            row.entry.label = words.as_str();
        }
        let count = usize::from(self.setting.choices());
        ListView {
            title: named.label,
            rows: rows.get(..count).unwrap_or(&rows),
            chosen: usize::from(self.chosen),
        }
        .draw(canvas);
    }
}

/// The icon and the words that name a tool.
const fn tool_entry(tool: Tool) -> Entry<'static> {
    let (icon, label) = match tool {
        Tool::Clock => (Icon::Schedule, "Clock"),
        Tool::Countdown => (Icon::HourglassTop, "Timer"),
        Tool::Stopwatch => (Icon::Timer, "Stopwatch"),
        Tool::Focus => (Icon::Target, "Focus"),
        Tool::Alarm => (Icon::Alarm, "Alarm"),
    };
    Entry { icon, label }
}

/// The tool list with one row highlighted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolList {
    pub chosen: ToolRow,
}

impl ToolList {
    const TITLE: &'static str = "Tools";

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let rows = ToolRow::ALL.map(|row| Row {
            entry: match row {
                ToolRow::Tool(tool) => tool_entry(tool),
                ToolRow::Timers => Entry {
                    icon: Icon::Timer,
                    label: TimersList::TITLE,
                },
                ToolRow::Gauges => page_entry(Sheet::Gauges),
            },
            value: "",
        });
        let chosen = ToolRow::ALL
            .iter()
            .position(|row| *row == self.chosen)
            .unwrap_or(0);
        ListView {
            title: Self::TITLE,
            rows: &rows,
            chosen,
        }
        .draw(canvas);
    }
}

/// The timers list of the tools that run and pause, with one tool highlighted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimersList {
    pub chosen: Tool,
}

impl TimersList {
    const TITLE: &'static str = "Timers";

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let rows = Tool::TIMERS.map(|tool| Row {
            entry: tool_entry(tool),
            value: "",
        });
        let chosen = Tool::TIMERS
            .iter()
            .position(|tool| *tool == self.chosen)
            .unwrap_or(0);
        ListView {
            title: Self::TITLE,
            rows: &rows,
            chosen,
        }
        .draw(canvas);
    }
}

/// The digits and the colons that a tool shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Digits {
    bytes: [u8; Self::LONGEST],
    length: usize,
}

/// The character of the digit in the ones place of a number.
fn digit(value: u32) -> u8 {
    b'0' + u8::try_from(value % 10).unwrap_or(0)
}

impl Digits {
    const LONGEST: usize = 8;
    const MINUTE_S: u32 = 60;
    const HOUR_S: u32 = 60 * Self::MINUTE_S;
    /// The longest time in minutes and seconds.
    const MOST_MINUTES_S: u32 = 99 * Self::MINUTE_S + 59;
    /// The longest time in hours, minutes, and seconds.
    const MOST_HOURS_S: u32 = 99 * Self::HOUR_S + Self::HOUR_S - 1;

    fn of(characters: &[u8]) -> Self {
        let mut bytes = [0; Self::LONGEST];
        let length = characters.len().min(Self::LONGEST);
        for (place, character) in bytes.iter_mut().zip(characters) {
            *place = *character;
        }
        Self { bytes, length }
    }

    /// Minutes and seconds, held at 99:59.
    fn minutes(total_s: u32) -> Self {
        let shown = total_s.min(Self::MOST_MINUTES_S);
        let (minutes, seconds) = (shown / Self::MINUTE_S, shown % Self::MINUTE_S);
        Self::of(&[
            digit(minutes / 10),
            digit(minutes),
            b':',
            digit(seconds / 10),
            digit(seconds),
        ])
    }

    /// Minutes and seconds under an hour, and hours, minutes, and seconds from an hour, held at 99:59:59.
    fn elapsed(total_s: u32) -> Self {
        if total_s < Self::HOUR_S {
            return Self::minutes(total_s);
        }
        let shown = total_s.min(Self::MOST_HOURS_S);
        let hours = shown / Self::HOUR_S;
        let (minutes, seconds) = (shown / Self::MINUTE_S % 60, shown % Self::MINUTE_S);
        let tens = (hours >= 10).then(|| digit(hours / 10));
        let rest = [
            digit(hours),
            b':',
            digit(minutes / 10),
            digit(minutes),
            b':',
            digit(seconds / 10),
            digit(seconds),
        ];
        let mut characters = [0; Self::LONGEST];
        let mut length = 0;
        for (place, character) in characters.iter_mut().zip(tens.into_iter().chain(rest)) {
            *place = character;
            length += 1;
        }
        Self::of(characters.get(..length).unwrap_or_default())
    }

    /// Hours and minutes of a minute of the day.
    fn minute_of_day(at: MinuteOfDay) -> Self {
        let (hours, minutes) = (u32::from(at.hour()), u32::from(at.minute()));
        Self::of(&[
            digit(hours / 10),
            digit(hours),
            b':',
            digit(minutes / 10),
            digit(minutes),
        ])
    }

    /// Hours and minutes of a time of day, or dashes before a host gave the time.
    fn time_of_day(time: Option<TimeOfDay>) -> Self {
        match time {
            Some(time) => {
                let (hours, minutes) = (u32::from(time.hour), u32::from(time.minute));
                Self::of(&[
                    digit(hours / 10),
                    digit(hours),
                    b':',
                    digit(minutes / 10),
                    digit(minutes),
                ])
            }
            None => Self::of(b"--:--"),
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        self.bytes
            .get(..self.length)
            .and_then(|bytes| core::str::from_utf8(bytes).ok())
            .unwrap_or("")
    }
}

/// The width of one character of a style in whole pixels.
fn character_width(style: TextStyle, character: char) -> i32 {
    let mut buffer = [0; 4];
    i32::from(style.width(character.encode_utf8(&mut buffer)))
}

/// The cell of a character: one width for each digit and the dash, and its own width for any other character.
fn cell(style: TextStyle, character: char) -> i32 {
    if character.is_ascii_digit() || character == '-' {
        ('0'..='9')
            .map(|digit| character_width(style, digit))
            .max()
            .unwrap_or(0)
    } else {
        character_width(style, character)
    }
}

/// The styles of large digits from the largest.
const DIGIT_STYLES: [TextStyle; 2] = [TextStyle::Value, TextStyle::Title];

/// Writes digits in cells of one width on a baseline, so a change of one digit moves no other character.
///
/// The digits take the largest style that holds them within the width.
fn in_cells(canvas: &mut Canvas<'_>, digits: &str, baseline: i32, width: i32) {
    let wide = |style: TextStyle| {
        digits
            .chars()
            .map(|character| cell(style, character))
            .sum::<i32>()
    };
    let style = DIGIT_STYLES
        .into_iter()
        .find(|style| wide(*style) <= width)
        .unwrap_or(TextStyle::Title);
    let mut left = MIDDLE - wide(style) / 2;
    for character in digits.chars() {
        let cell = cell(style, character);
        canvas.line(
            style,
            core::iter::once(character),
            Position {
                x: Length::half_px(2 * left + cell),
                y: Length::px(baseline),
            },
            Align::Middle,
            Ink::White,
        );
        left += cell;
    }
}

/// The layout that the tool views, the battery view, and the dial share: a name over large digits and a state under them.
struct Stated<'a> {
    name: &'a str,
    /// The widest that the name grows before it takes a smaller style.
    name_width: u16,
    digits: &'a str,
    state: &'a str,
}

impl Stated<'_> {
    const NAME: Position = Position::px(MIDDLE, 150);
    const NAME_WIDTH: u16 = 280;
    /// The baseline of the digits.
    const DIGITS_ROW: i32 = 282;
    /// The widest that the digits grow in the largest style that holds them.
    const DIGITS_WIDTH: i32 = 380;
    const STATE: Position = Position::px(MIDDLE, 344);
    const STATE_WIDTH: u16 = 320;

    fn draw(&self, canvas: &mut Canvas<'_>) {
        canvas.text_within(
            &ROW_STYLES,
            self.name,
            Self::NAME,
            Align::Middle,
            self.name_width,
            Ink::White,
        );
        in_cells(canvas, self.digits, Self::DIGITS_ROW, Self::DIGITS_WIDTH);
        canvas.text_within(
            &ROW_STYLES,
            self.state,
            Self::STATE,
            Align::Middle,
            Self::STATE_WIDTH,
            Ink::White,
        );
    }
}

/// The analog face of the clock: a mark at each hour near the rim and three hands from the middle.
struct Face {
    time: Option<TimeOfDay>,
}

impl Face {
    /// The distance of the outer end of each hour mark, inside the band of the rim arcs.
    const MARK_OUTER: i32 = 200;
    const MARK_INNER: i32 = 182;
    const QUARTER_MARK_INNER: i32 = 168;
    const MARK_THICKNESS: i32 = 4;
    const QUARTER_MARK_THICKNESS: i32 = 8;
    const HOUR_HAND: (i32, i32) = (110, 12);
    const MINUTE_HAND: (i32, i32) = (160, 8);
    const SECOND_HAND: (i32, i32) = (172, 3);
    const HUB_RADIUS: i32 = 9;
    const NOT_SET: Position = Position::px(MIDDLE, 252);
    const NOT_SET_WIDTH: u16 = 240;
    const SECONDS_PER_HALF_DAY: i32 = 12 * 3_600;

    /// The point at a distance from the middle in a direction, rounded to half a pixel.
    fn at(angle: Angle, distance: i32) -> Position {
        let (across, down) = angle.direction();
        let half = |part: i32| 2 * MIDDLE + 2 * distance * part / Angle::UNIT;
        Position {
            x: Length::half_px(half(across)),
            y: Length::half_px(half(down)),
        }
    }

    /// The direction of a hand that turns once in a period, from the seconds that passed in that period.
    fn hand_angle(seconds: i32, period: i32) -> Angle {
        Angle::steps(seconds * i32::from(Angle::TURN) / period)
    }

    fn hand(canvas: &mut Canvas<'_>, angle: Angle, (length, thickness): (i32, i32)) {
        canvas.capsule(
            Position::CENTER,
            Self::at(angle, length),
            Length::px(thickness),
            Ink::White,
        );
    }

    fn draw(&self, canvas: &mut Canvas<'_>) {
        for hour in 0..12 {
            let angle = Angle::degrees(hour * 30);
            let (inner, thickness) = if hour % 3 == 0 {
                (Self::QUARTER_MARK_INNER, Self::QUARTER_MARK_THICKNESS)
            } else {
                (Self::MARK_INNER, Self::MARK_THICKNESS)
            };
            canvas.capsule(
                Self::at(angle, inner),
                Self::at(angle, Self::MARK_OUTER),
                Length::px(thickness),
                Ink::White,
            );
        }
        let Some(time) = self.time else {
            canvas.text_within(
                &ROW_STYLES,
                "Not set",
                Self::NOT_SET,
                Align::Middle,
                Self::NOT_SET_WIDTH,
                Ink::White,
            );
            return;
        };
        let (hour, minute, second) = (
            i32::from(time.hour % 12),
            i32::from(time.minute),
            i32::from(time.second),
        );
        let of_hour = minute * 60 + second;
        Self::hand(
            canvas,
            Self::hand_angle(hour * 3_600 + of_hour, Self::SECONDS_PER_HALF_DAY),
            Self::HOUR_HAND,
        );
        Self::hand(canvas, Self::hand_angle(of_hour, 3_600), Self::MINUTE_HAND);
        Self::hand(canvas, Self::hand_angle(second, 60), Self::SECOND_HAND);
        canvas.disc(Position::CENTER, Length::px(Self::HUB_RADIUS), Ink::White);
    }
}

/// The view of one tool: its name, its time, its state, and the share of its time along the rim.
///
/// The clock draws an analog face in place of its name, its digits, and its state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolView {
    pub readout: Readout,
}

impl ToolView {
    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        if let Readout::Clock(time) = self.readout {
            Face { time }.draw(canvas);
            return;
        }
        Stated {
            name: tool_entry(self.readout.tool()).label,
            name_width: Stated::NAME_WIDTH,
            digits: self.digits().as_str(),
            state: self.state(),
        }
        .draw(canvas);
        if let Some(share) = self.share() {
            rim(canvas, share);
        }
        if let Readout::Focus { phase, works, .. } = self.readout {
            let rounds = i32::from(Focus::LONG_REST_EVERY);
            let ended = match phase {
                Phase::LongRest => rounds,
                Phase::Work | Phase::Rest => i32::from(works) % rounds,
            };
            marks(canvas, rounds, |dot| dot < ended);
        }
    }

    /// The share of its time that the tool draws along the rim.
    fn share(&self) -> Option<Level> {
        let percent = |part: u32, whole: u32| {
            let share = u64::from(part) * 100 / u64::from(whole.max(1));
            Level::percent(u8::try_from(share).unwrap_or(u8::MAX))
        };
        let minute = Digits::MINUTE_S;
        match self.readout {
            Readout::Clock(_) | Readout::Alarm { .. } => None,
            Readout::Countdown { left_s, set_s, .. } => Some(percent(left_s, set_s)),
            Readout::Stopwatch { elapsed_s, .. } => Some(percent(elapsed_s % minute, minute)),
            Readout::Focus { phase, left_s, .. } => {
                let length_s = phase.length_us() / 1_000_000;
                Some(percent(left_s, u32::try_from(length_s).unwrap_or(u32::MAX)))
            }
        }
    }

    /// The time that the tool shows.
    #[must_use]
    pub fn digits(&self) -> Digits {
        match self.readout {
            Readout::Clock(time) => Digits::time_of_day(time),
            Readout::Countdown { left_s, .. } | Readout::Focus { left_s, .. } => {
                Digits::minutes(left_s)
            }
            Readout::Stopwatch { elapsed_s, .. } => Digits::elapsed(elapsed_s),
            Readout::Alarm { at, .. } => Digits::minute_of_day(at),
        }
    }

    /// Whether the tool runs, waits at its start, or pauses, and the end that shows.
    #[must_use]
    pub fn state(&self) -> &'static str {
        match self.readout {
            Readout::Clock(None) => "Not set",
            Readout::Clock(Some(_)) => "",
            Readout::Countdown { done: true, .. } => "Done",
            Readout::Countdown { running: true, .. } | Readout::Stopwatch { running: true, .. } => {
                "Running"
            }
            Readout::Countdown { left_s, set_s, .. } if left_s == set_s => "Ready",
            Readout::Stopwatch { elapsed_s: 0, .. } => "Ready",
            Readout::Countdown { .. } | Readout::Stopwatch { .. } => "Paused",
            Readout::Focus {
                phase, done: true, ..
            } => match phase {
                Phase::Work => "Rest done",
                Phase::Rest | Phase::LongRest => "Work done",
            },
            Readout::Focus {
                phase,
                running: true,
                ..
            } => match phase {
                Phase::Work => "Work",
                Phase::Rest => "Rest",
                Phase::LongRest => "Long rest",
            },
            Readout::Focus { phase, left_s, .. } => {
                let ready = u64::from(left_s) * 1_000_000 == phase.length_us();
                match (phase, ready) {
                    (Phase::Work, true) => "Work ready",
                    (Phase::Work, false) => "Work paused",
                    (Phase::Rest, true) => "Rest ready",
                    (Phase::Rest, false) => "Rest paused",
                    (Phase::LongRest, true) => "Long rest ready",
                    (Phase::LongRest, false) => "Long rest paused",
                }
            }
            Readout::Alarm { done: true, .. } => "Ringing",
            Readout::Alarm { armed: false, .. } => "Off",
            Readout::Alarm {
                clock_set: false, ..
            } => "Clock not set",
            Readout::Alarm { .. } => "On",
        }
    }
}

/// The icon and the name of a page on the row that opens it.
const fn page_entry(sheet: Sheet) -> Entry<'static> {
    match sheet {
        Sheet::Bus => Entry {
            icon: Icon::SwapVert,
            label: BusSheet::TITLE,
        },
        Sheet::Usb => Entry {
            icon: Icon::Usb,
            label: UsbSheet::TITLE,
        },
        Sheet::Card => Entry {
            icon: Icon::SdCard,
            label: CardSheet::TITLE,
        },
        Sheet::Link => Entry {
            icon: Icon::SwapHoriz,
            label: LinkSheet::TITLE,
        },
        Sheet::Profiles => Entry {
            icon: Icon::Apps,
            label: ProfilesSheet::TITLE,
        },
        Sheet::Audio => Entry {
            icon: Icon::VolumeUp,
            label: AudioSheet::TITLE,
        },
        Sheet::Microphones => Entry {
            icon: Icon::Mic,
            label: MicrophonesSheet::TITLE,
        },
        Sheet::Program => Entry {
            icon: Icon::Info,
            label: ProgramSheet::TITLE,
        },
        Sheet::Wifi => Entry {
            icon: Icon::Wifi,
            label: WifiSheet::TITLE,
        },
        Sheet::Gauges => Entry {
            icon: Icon::Speed,
            label: GaugesSheet::TITLE,
        },
    }
}

/// The diagnostics list of the sheets of answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagnosticsList {
    pub chosen: Sheet,
}

impl DiagnosticsList {
    const TITLE: &'static str = "Diagnostics";

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let rows = Sheet::LISTED.map(|sheet| Row {
            entry: page_entry(sheet),
            value: "",
        });
        let chosen = Sheet::LISTED
            .iter()
            .position(|sheet| *sheet == self.chosen)
            .unwrap_or(0);
        ListView {
            title: Self::TITLE,
            rows: &rows,
            chosen,
        }
        .draw(canvas);
    }
}

/// One line of words that fits a fixed buffer, which drops the bytes past its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    bytes: [u8; Self::LONGEST],
    length: usize,
}

impl Line {
    /// The longest line, which three samples at the low end of the range take after their label.
    const LONGEST: usize = 32;
    const HEX: &'static [u8; 16] = b"0123456789ABCDEF";

    const fn new() -> Self {
        Self {
            bytes: [0; Self::LONGEST],
            length: 0,
        }
    }

    fn push(&mut self, byte: u8) {
        if let Some(place) = self.bytes.get_mut(self.length) {
            *place = byte;
            self.length += 1;
        }
    }

    fn text(mut self, text: &str) -> Self {
        for byte in text.bytes() {
            self.push(byte);
        }
        self
    }

    /// Adds a byte in two hexadecimal digits.
    fn hex(mut self, byte: u8) -> Self {
        for digit in [byte >> 4, byte & 0x0F] {
            self.push(Self::HEX.get(usize::from(digit)).copied().unwrap_or(b'?'));
        }
        self
    }

    /// The largest counter that a line shows in full.
    const MOST_COUNTER: u32 = 99_999;

    /// Adds a counter in decimal digits up to 99,999, and a plus sign past that.
    fn counter(self, counter: u32) -> Self {
        let line = self.digits(u64::from(counter.min(Self::MOST_COUNTER)));
        if counter > Self::MOST_COUNTER {
            line.text("+")
        } else {
            line
        }
    }

    /// Adds an amount of bytes in decimal units: tenths of a gigabyte, whole megabytes, or whole kilobytes.
    ///
    /// Each unit drops the rest below its last digit, so a line never shows more space than the card holds.
    fn size(self, bytes: u64) -> Self {
        const KILO: u64 = 1_000;
        const MEGA: u64 = 1_000_000;
        const GIGA: u64 = 1_000_000_000;
        if bytes >= GIGA {
            self.digits(bytes / GIGA)
                .text(".")
                .digits(bytes % GIGA / (GIGA / 10))
                .text(" GB")
        } else if bytes >= MEGA {
            self.digits(bytes / MEGA).text(" MB")
        } else {
            self.digits(bytes / KILO).text(" kB")
        }
    }

    /// Adds a count in decimal digits with its sign.
    fn count(mut self, count: i16) -> Self {
        if count < 0 {
            self.push(b'-');
        }
        self.digits(u64::from(count.unsigned_abs()))
    }

    /// Adds a value in decimal digits.
    fn digits(mut self, value: u64) -> Self {
        let mut magnitude = value;
        let mut digits = [0; 20];
        let mut used = 0;
        loop {
            if let Some(place) = digits.get_mut(used) {
                *place = b'0' + u8::try_from(magnitude % 10).unwrap_or(0);
                used += 1;
            }
            magnitude /= 10;
            if magnitude == 0 {
                break;
            }
        }
        for digit in digits.iter().take(used).rev() {
            self.push(*digit);
        }
        self
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        self.bytes
            .get(..self.length)
            .and_then(|bytes| core::str::from_utf8(bytes).ok())
            .unwrap_or("")
    }
}

/// The sheet of the answers of the power manager, the motion sensor, and the real-time clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusSheet {
    pub answers: BusAnswers,
}

impl BusSheet {
    const TITLE: &'static str = "Bus";
    const TITLE_PLACE: Position = Position::px(MIDDLE, 98);
    const TITLE_WIDTH: u16 = 220;
    /// The baselines of the lines, from the top.
    const ROWS: [i32; 4] = [176, 234, 292, 350];
    /// The widths of the lines, with the most for the sample, which sits near the middle where the panel is widest.
    const WIDTHS: [u16; 4] = [380, 380, 420, 380];

    /// The words of each line: the power manager, the motion sensor, its last sample, and the clock.
    #[must_use]
    pub fn lines(&self) -> [Line; 4] {
        let BusAnswers {
            power,
            motion,
            clock,
        } = self.answers;
        let unanswered = |line: Line, answer: Answer<()>| match answer {
            Answer::Unread => line.text("not read"),
            Answer::Silent => line.text("no answer"),
            Answer::Foreign(identity) => line.text("chip ").hex(identity),
            Answer::Read(()) => line,
        };
        let power = match power {
            Answer::Read(registers) => Line::new()
                .text("Power ")
                .hex(registers.identity)
                .text(" ")
                .hex(registers.status_1)
                .text(" ")
                .hex(registers.status_2)
                .text(" ")
                .hex(registers.percent),
            Answer::Unread | Answer::Silent | Answer::Foreign(_) => {
                unanswered(Line::new().text("Power "), Self::shape(power))
            }
        };
        let sample = Line::new().text("Sample ");
        let (motion, sample) = match motion {
            Answer::Read(answer) => (
                Line::new()
                    .text("Motion ")
                    .hex(answer.identity)
                    .text(if answer.set_up {
                        " set up"
                    } else {
                        " no setup"
                    }),
                match answer.sample {
                    Some([x, y, z]) => sample.count(x).text(" ").count(y).text(" ").count(z),
                    None => sample.text("none"),
                },
            ),
            Answer::Unread | Answer::Silent | Answer::Foreign(_) => (
                unanswered(Line::new().text("Motion "), Self::shape(motion)),
                sample.text("none"),
            ),
        };
        let clock = match clock {
            Answer::Read(answer) => Line::new()
                .text(if answer.stopped {
                    "Clock stopped "
                } else {
                    "Clock running "
                })
                .hex(answer.free_byte),
            Answer::Unread | Answer::Silent | Answer::Foreign(_) => {
                unanswered(Line::new().text("Clock "), Self::shape(clock))
            }
        };
        [power, motion, sample, clock]
    }

    /// The kind of an answer without its values.
    fn shape<T: Copy>(answer: Answer<T>) -> Answer<()> {
        match answer {
            Answer::Unread => Answer::Unread,
            Answer::Silent => Answer::Silent,
            Answer::Foreign(identity) => Answer::Foreign(identity),
            Answer::Read(_) => Answer::Read(()),
        }
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        canvas.text_within(
            &SMALL_STYLES,
            Self::TITLE,
            Self::TITLE_PLACE,
            Align::Middle,
            Self::TITLE_WIDTH,
            Ink::White,
        );
        for ((line, row), width) in self.lines().iter().zip(Self::ROWS).zip(Self::WIDTHS) {
            canvas.text_within(
                &ROW_STYLES,
                line.as_str(),
                Position::px(MIDDLE, row),
                Align::Middle,
                width,
                Ink::White,
            );
        }
    }
}

/// The sheet of the counters of the USB port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsbSheet {
    pub counters: UsbCounters,
}

impl UsbSheet {
    const TITLE: &'static str = "USB";
    /// The baselines of the lines, from the top.
    const ROWS: [i32; 5] = [156, 206, 256, 306, 356];
    /// The widths of the lines, with the most near the middle where the panel is widest.
    const WIDTHS: [u16; 5] = [380, 400, 420, 400, 380];

    /// The words of each line: the host, the taken and the failed reports, the downs, and the dropped instrument sets.
    #[must_use]
    pub fn lines(&self) -> [Line; 5] {
        let counters = self.counters;
        [
            Line::new().text(if counters.ready {
                "Host ready"
            } else {
                "No host"
            }),
            Line::new().text("Taken ").counter(counters.taken),
            Line::new().text("Failed ").counter(counters.failed),
            Line::new().text("Downs ").counter(counters.downs),
            Line::new()
                .text("MIDI dropped ")
                .counter(counters.midi_dropped),
        ]
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        sheet(
            canvas,
            Self::TITLE,
            &self.lines(),
            &Self::ROWS,
            &Self::WIDTHS,
        );
    }
}

/// The sheet of the card slot: the answer of its last check, the size and the free space of a ready card, and the key that checks again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardSheet {
    /// The answer of the last check, or none before the first one.
    pub answer: Option<CardAnswer>,
}

impl CardSheet {
    const TITLE: &'static str = "Card";
    /// The baselines of the lines, from the top.
    const ROWS: [i32; 4] = [181, 231, 281, 331];
    /// The widths of the lines, with the most near the middle where the panel is widest.
    const WIDTHS: [u16; 4] = [400, 420, 420, 400];

    /// The words of each line: the answer, the size, the free space, and the key that checks again.
    #[must_use]
    pub fn lines(&self) -> [Line; 4] {
        let (state, space) = match self.answer {
            None => ("Not checked", None),
            Some(CardAnswer::Silent) => ("No card", None),
            Some(CardAnswer::Unformatted) => ("No file system", None),
            Some(CardAnswer::Ready { size, free }) => ("Card ready", Some((size, free))),
        };
        let amount = |label: &str, bytes: Option<u64>| match bytes {
            Some(bytes) => Line::new().text(label).size(bytes),
            None => Line::new().text(label).text("-"),
        };
        [
            Line::new().text(state),
            amount("Size ", space.map(|(size, _)| size)),
            amount("Free ", space.map(|(_, free)| free)),
            Line::new().text("BOOT checks again"),
        ]
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        sheet(
            canvas,
            Self::TITLE,
            &self.lines(),
            &Self::ROWS,
            &Self::WIDTHS,
        );
    }
}

/// The sheet of the counters of the host link on the serial interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkSheet {
    pub counters: LinkCounters,
}

impl LinkSheet {
    const TITLE: &'static str = "Host link";
    /// The baselines of the lines, from the top.
    const ROWS: [i32; 3] = [206, 256, 306];
    /// The widths of the lines, with the most near the middle where the panel is widest.
    const WIDTHS: [u16; 3] = [400, 420, 400];

    /// The words of each line: the frames, the refused frames, and the departures of the program.
    #[must_use]
    pub fn lines(&self) -> [Line; 3] {
        let counters = self.counters;
        [
            Line::new().text("Frames ").counter(counters.frames),
            Line::new().text("Refused ").counter(counters.refused),
            Line::new().text("Departures ").counter(counters.departures),
        ]
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        sheet(
            canvas,
            Self::TITLE,
            &self.lines(),
            &Self::ROWS,
            &Self::WIDTHS,
        );
    }
}

/// The sheet of the output path of the playback codec and of what became of each sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSheet {
    pub counters: AudioCounters,
}

impl AudioSheet {
    const TITLE: &'static str = "Audio";
    /// The baselines of the lines, from the top.
    const ROWS: [i32; 4] = [176, 234, 292, 350];
    /// The widths of the lines, with the most near the middle where the panel is widest.
    const WIDTHS: [u16; 4] = [380, 420, 420, 380];

    /// The words of each line: the output path, the sounds that played, the refused ones, and the dropped ones.
    #[must_use]
    pub fn lines(&self) -> [Line; 4] {
        let counters = self.counters;
        [
            Line::new().text(match counters.path {
                None => "Path closed",
                Some(CodecPath::Running) => "Path running",
                Some(CodecPath::Stopped) => "Path stopped",
                Some(CodecPath::Failed) => "Path failed",
            }),
            Line::new().text("Sounds ").counter(counters.sounds),
            Line::new().text("Refused ").counter(counters.refused),
            Line::new().text("Dropped ").counter(counters.dropped),
        ]
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        sheet(
            canvas,
            Self::TITLE,
            &self.lines(),
            &Self::ROWS,
            &Self::WIDTHS,
        );
    }
}

/// The sheet of the input path and of the level of each microphone over the last second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MicrophonesSheet {
    pub reading: MicrophoneReading,
}

impl MicrophonesSheet {
    const TITLE: &'static str = "Microphones";
    /// The baselines of the lines, from the top.
    const ROWS: [i32; 3] = [206, 256, 306];
    /// The widths of the lines, with the most near the middle where the panel is widest.
    const WIDTHS: [u16; 3] = [400, 420, 400];

    /// The words of each line: the input path, then the level of the left and of the right microphone.
    ///
    /// A level shows dashes for a second without frames and `silent` for a second of silent frames.
    #[must_use]
    pub fn lines(&self) -> [Line; 3] {
        let level = |name: &str, peak: Option<u16>| {
            let line = Line::new().text(name);
            match PeakLevel::of(peak) {
                PeakLevel::Unread => line.text("--"),
                PeakLevel::Silent => line.text("silent"),
                PeakLevel::Below(below) => line.count(-i16::from(below)).text(" dB"),
            }
        };
        let [left, right] = self.reading.peaks;
        [
            Line::new().text(match self.reading.path {
                None => "Input closed",
                Some(CodecPath::Running) => "Input running",
                Some(CodecPath::Stopped) => "Input stopped",
                Some(CodecPath::Failed) => "Input failed",
            }),
            level("Left ", left),
            level("Right ", right),
        ]
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        sheet(
            canvas,
            Self::TITLE,
            &self.lines(),
            &Self::ROWS,
            &Self::WIDTHS,
        );
    }
}

/// The sheet of the link to the network of the kept credentials, of the last synchronization of the clock, and of the client of the broker.
///
/// It names no byte of the network name and no field of the broker, so the frame of the page holds no credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WifiSheet {
    pub reading: WifiReading,
    /// Where the client of the broker for Home Assistant stands.
    pub broker: ClientPhase,
}

impl WifiSheet {
    const TITLE: &'static str = "Wi-Fi";
    /// The baselines of the lines, from the top.
    const ROWS: [i32; 4] = [181, 231, 281, 331];
    /// The widths of the lines, with the most near the middle where the panel is widest.
    const WIDTHS: [u16; 4] = [400, 420, 420, 400];

    /// The words of each line: the link, the failed joins in a row, the last synchronization of the clock, and the client of the broker.
    #[must_use]
    pub fn lines(&self) -> [Line; 4] {
        let WifiReading { station, time } = self.reading;
        let (link, failures) = match station {
            Station::Unset => ("No network", 0),
            Station::Joining { failures } => ("Joining", failures),
            Station::Waiting { failures } => ("Waiting to join", failures),
            Station::Up { .. } => ("Joined", 0),
        };
        [
            Line::new().text(link),
            Line::new()
                .text("Failed joins ")
                .counter(u32::from(failures)),
            Line::new().text(match time {
                TimeSync::Unsynced => "Time not synced",
                TimeSync::Synced => "Time synced",
                TimeSync::Failed => "Time sync failed",
            }),
            Line::new().text(match self.broker {
                ClientPhase::Unset => "No broker",
                ClientPhase::Parked => "Broker waits for Wi-Fi",
                ClientPhase::Connecting => "Connecting to broker",
                ClientPhase::Connected => "Broker connected",
            }),
        ]
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        sheet(
            canvas,
            Self::TITLE,
            &self.lines(),
            &Self::ROWS,
            &Self::WIDTHS,
        );
    }
}

/// The sheet of the start of each part of the program and of the counters that the program keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramSheet {
    pub reading: ProgramReading,
}

impl ProgramSheet {
    const TITLE: &'static str = "Program";
    /// The baselines of the lines, from the top.
    const ROWS: [i32; 5] = [156, 206, 256, 306, 356];
    /// The widths of the lines, with the most near the middle where the panel is widest.
    const WIDTHS: [u16; 5] = [380, 400, 420, 400, 380];

    /// The parts in the order of their start, each by the word that begins a line and the word within one.
    const PARTS: [(&'static str, &'static str); 4] = [
        ("USB", "USB"),
        ("Guard", "guard"),
        ("Store", "store"),
        ("Stream", "stream"),
    ];

    /// The words of each line: the parts that failed to start, the reads of the sampler in a second with the lost samples, the guard repairs, the panel starts, and the free stack.
    ///
    /// A start in which every part failed takes words of its own, because the list of all four parts outgrows the top line.
    /// A rate before two readings and a stack that the program can't read show dashes.
    #[must_use]
    pub fn lines(&self) -> [Line; 5] {
        let reading = self.reading;
        let start = reading.start.map_or_else(
            || Line::new().text("Not read"),
            |start| {
                let started = [start.usb, start.guard, start.store, start.stream];
                let mut failed = Self::PARTS
                    .iter()
                    .zip(started)
                    .filter(|(_, up)| !up)
                    .map(|(words, _)| words);
                let Some((first, _)) = failed.next() else {
                    return Line::new().text("All parts started");
                };
                if started.iter().all(|up| !up) {
                    return Line::new().text("No part started");
                }
                failed
                    .fold(Line::new().text(first), |line, (_, within)| {
                        line.text(", ").text(within)
                    })
                    .text(" failed")
            },
        );
        let reads = Line::new().text("Reads ");
        let reads = match reading.read_rate {
            Some(rate) => reads.counter(rate),
            None => reads.text("--"),
        };
        let stack = Line::new().text("Stack free ");
        [
            start,
            reads.text("/s, lost ").counter(reading.lost),
            Line::new().text("Guard repairs ").counter(reading.repairs),
            Line::new()
                .text("Panel starts ")
                .counter(reading.panel_starts),
            match reading.stack_free {
                Some(bytes) => stack.digits(u64::from(bytes)).text(" B"),
                None => stack.text("--"),
            },
        ]
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        sheet(
            canvas,
            Self::TITLE,
            &self.lines(),
            &Self::ROWS,
            &Self::WIDTHS,
        );
    }
}

/// The profile of each slot by name, and the slot in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shelf {
    /// The name of the profile in each slot, or none for an empty slot.
    pub names: [Option<Name>; SLOTS],
    /// The slot whose profile the device uses.
    pub in_use: u8,
}

/// The sheet of the profile slots: the slot in use, and the number and the profile of each slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfilesSheet {
    pub shelf: Shelf,
}

impl ProfilesSheet {
    const TITLE: &'static str = "Profiles";
    /// The line of the slot in use and one line for each slot.
    const LINES: usize = SLOTS + 1;
    /// The baselines of the lines, from the top.
    const ROWS: [i32; Self::LINES] = [156, 206, 256, 306, 356];
    /// The widths of the lines, with the most near the middle where the panel is widest.
    const WIDTHS: [u16; Self::LINES] = [380, 400, 420, 400, 380];

    /// The words of each line: the slot in use, then the number of each slot with the name of its profile or `Empty`.
    ///
    /// The slot in use takes a line of its own, so the longest name still fits its line.
    #[must_use]
    pub fn lines(&self) -> [Line; Self::LINES] {
        core::array::from_fn(|line| match line.checked_sub(1) {
            None => Line::new()
                .text("Slot ")
                .digits(u64::from(self.shelf.in_use) + 1)
                .text(" in use"),
            Some(slot) => {
                let numbered = Line::new().digits(slot as u64 + 1).text(" ");
                match self.shelf.names.get(slot).copied().flatten() {
                    Some(name) => numbered.text(name.as_str()),
                    None => numbered.text("Empty"),
                }
            }
        })
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        sheet(
            canvas,
            Self::TITLE,
            &self.lines(),
            &Self::ROWS,
            &Self::WIDTHS,
        );
    }
}

/// Draws a sheet: its title at the top and each line on its baseline within its width.
fn sheet(canvas: &mut Canvas<'_>, title: &str, lines: &[Line], rows: &[i32], widths: &[u16]) {
    canvas.text_within(
        &SMALL_STYLES,
        title,
        BusSheet::TITLE_PLACE,
        Align::Middle,
        BusSheet::TITLE_WIDTH,
        Ink::White,
    );
    for ((line, row), width) in lines.iter().zip(rows).zip(widths) {
        canvas.text_within(
            &ROW_STYLES,
            line.as_str(),
            Position::px(MIDDLE, *row),
            Align::Middle,
            *width,
            Ink::White,
        );
    }
}

/// The view of the battery: its name, its charge in percent, what its charger does, and its charge along the rim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatteryView {
    pub battery: Battery,
}

impl BatteryView {
    const NAME: &'static str = "Battery";

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        Stated {
            name: Self::NAME,
            name_width: Stated::NAME_WIDTH,
            digits: self.digits().as_str(),
            state: self.state(),
        }
        .draw(canvas);
        if let Battery::Present { level, .. } = self.battery {
            rim(canvas, Level::percent(level.percent()));
        }
    }

    /// The charge in percent, or dashes without a reading of a battery.
    #[must_use]
    pub fn digits(&self) -> Digits {
        Digits::of(Words::battery(self.battery).as_str().as_bytes())
    }

    /// What the charger does, or why the view shows no charge.
    #[must_use]
    pub const fn state(&self) -> &'static str {
        match self.battery {
            Battery::Present { charge, .. } => match charge {
                Charge::Charging => "Charging",
                Charge::Charged => "Charged",
                Charge::Discharging => "On battery",
                Charge::Idle => "Not charging",
            },
            Battery::Absent => "No battery",
            Battery::Unread => "Not read",
        }
    }
}

/// The dial of a host: its label over its value, its bounds under the value, and the share of its range along the rim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialView {
    pub dial: Dial,
}

impl DialView {
    /// The widest that the label grows, so twelve of the widest characters fit in the smaller style of a row.
    const LABEL_WIDTH: u16 = 360;

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        Stated {
            name: self.dial.label().as_str(),
            name_width: Self::LABEL_WIDTH,
            digits: self.digits().as_str(),
            state: self.bounds().as_str(),
        }
        .draw(canvas);
        rim(canvas, Level::percent(self.dial.share()));
    }

    /// The value with its sign.
    #[must_use]
    pub fn digits(&self) -> Line {
        Line::new().count(self.dial.value())
    }

    /// The lowest and the highest bound.
    #[must_use]
    pub fn bounds(&self) -> Line {
        Line::new()
            .count(self.dial.lowest())
            .text(" to ")
            .count(self.dial.highest())
    }
}

/// The sheet of the gauges that a host gives: each gauge as words over a bar, and the departure of the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GaugesSheet {
    pub gauges: HostGauges,
}

impl GaugesSheet {
    const TITLE: &'static str = "Gauges";
    /// The baseline of the state line under the title.
    const STATE_ROW: i32 = 140;
    const STATE_WIDTH: u16 = 300;
    /// The baselines of the words of the gauges, from the top.
    const ROWS: [i32; 4] = [192, 254, 316, 378];
    const ROW_WIDTH: u16 = 360;
    /// The rows from the baseline of the words of a gauge to the top of its bar.
    const BAR_DROP: i32 = 12;
    const BAR_WIDTH: i32 = 260;
    const BAR_HEIGHT: i32 = 16;
    /// The space between the outline of a bar and its filled share.
    const BAR_INSET: i32 = 4;

    /// The words of the state line under the title and of each gauge in its order.
    ///
    /// The state line states that no host gave gauges or that the host of the gauges left, and the first line under it says where gauges come from.
    #[must_use]
    pub fn lines(&self) -> [Line; 5] {
        let mut lines = [Line::new(); 5];
        let (state, gauges) = match &self.gauges {
            HostGauges::Unset => {
                lines[0] = Line::new().text("No gauges");
                lines[1] = Line::new().text("A host sends them");
                return lines;
            }
            HostGauges::Live(gauges) => ("", gauges),
            HostGauges::Left(gauges) => ("Host left", gauges),
        };
        lines[0] = Line::new().text(state);
        for (line, gauge) in lines.iter_mut().skip(1).zip(gauges.as_slice()) {
            *line = Line::new()
                .text(gauge.label().as_str())
                .text(" ")
                .digits(u64::from(gauge.percent()))
                .text("%");
        }
        lines
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        canvas.text_within(
            &SMALL_STYLES,
            Self::TITLE,
            BusSheet::TITLE_PLACE,
            Align::Middle,
            BusSheet::TITLE_WIDTH,
            Ink::White,
        );
        let [state, words @ ..] = self.lines();
        canvas.text_within(
            &ROW_STYLES,
            state.as_str(),
            Position::px(MIDDLE, Self::STATE_ROW),
            Align::Middle,
            Self::STATE_WIDTH,
            Ink::White,
        );
        for (line, row) in words.iter().zip(Self::ROWS) {
            canvas.text_within(
                &ROW_STYLES,
                line.as_str(),
                Position::px(MIDDLE, row),
                Align::Middle,
                Self::ROW_WIDTH,
                Ink::White,
            );
        }
        let gauges = match &self.gauges {
            HostGauges::Unset => return,
            HostGauges::Live(gauges) | HostGauges::Left(gauges) => gauges.as_slice(),
        };
        for (gauge, row) in gauges.iter().zip(Self::ROWS) {
            Self::bar(canvas, row + Self::BAR_DROP, gauge.percent());
        }
    }

    /// Draws the outline of a bar and fills the share of its percentage inside the outline.
    fn bar(canvas: &mut Canvas<'_>, top: i32, percent: u8) {
        let outline = Rectangle {
            left: Length::px(MIDDLE - Self::BAR_WIDTH / 2),
            top: Length::px(top),
            width: Length::px(Self::BAR_WIDTH),
            height: Length::px(Self::BAR_HEIGHT),
        };
        let corner = Self::BAR_HEIGHT / 2;
        canvas.rounded_rectangle(outline, Length::px(corner), Ink::White);
        let inner = Rectangle {
            left: Length::px(MIDDLE - Self::BAR_WIDTH / 2 + STROKE),
            top: Length::px(top + STROKE),
            width: Length::px(Self::BAR_WIDTH - 2 * STROKE),
            height: Length::px(Self::BAR_HEIGHT - 2 * STROKE),
        };
        canvas.rounded_rectangle(inner, Length::px(corner - STROKE), Ink::Black);
        let room = Self::BAR_WIDTH - 2 * Self::BAR_INSET;
        let share = Rectangle {
            left: Length::px(MIDDLE - Self::BAR_WIDTH / 2 + Self::BAR_INSET),
            top: Length::px(top + Self::BAR_INSET),
            width: Length::px(room * i32::from(Level::percent(percent).value()) / 100),
            height: Length::px(Self::BAR_HEIGHT - 2 * Self::BAR_INSET),
        };
        canvas.rounded_rectangle(share, Length::px(corner - Self::BAR_INSET), Ink::White);
    }
}

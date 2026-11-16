//! The screens of the device, each drawn from plain values.
//!
//! Every region that a contact can choose comes from the layouts of the core, so a screen draws what a contact hits.

use device_core::{
    binding::Profile,
    input::target::Target,
    layout::{self, GRID_CELLS, RING_CENTER, RING_SLOTS},
    settings::{Haptics, Rotation, Setting, Settings},
    system::{SystemRow, SystemRows},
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
}

impl LayerView<'_> {
    const ICON: Position = Position::px(MIDDLE, 168);
    const NAME: Position = Position::px(MIDDLE, 300);
    const NAME_WIDTH: u16 = 360;
    const LEVEL: Position = Position::px(MIDDLE, 346);
    const DOTS_ROW: i32 = 384;
    const DOT_RADIUS: i32 = 7;
    const DOT_PITCH: i32 = 26;
    const ARC_RADIUS: i32 = 230;
    const ARC_THICKNESS: i32 = 16;
    const ARC_START: Angle = Angle::degrees(225);
    const ARC_DEGREES: i32 = 270;

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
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
            Self::arc(canvas, level);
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
        for dot in 0..count {
            let center = Position {
                x: Length::half_px(2 * MIDDLE + Self::DOT_PITCH * (2 * dot - (count - 1))),
                y: Length::px(Self::DOTS_ROW),
            };
            let radius = Length::px(Self::DOT_RADIUS);
            if dot == active {
                canvas.disc(center, radius, Ink::White);
            } else {
                canvas.ring(center, radius, Length::px(STROKE), Ink::White);
            }
        }
    }

    /// Draws a thin track along the rim and a thick arc over the share that the level covers.
    fn arc(canvas: &mut Canvas<'_>, level: Level) {
        let whole = Sweep::degrees(Self::ARC_DEGREES);
        let track = Self::ARC_RADIUS - (Self::ARC_THICKNESS - STROKE) / 2;
        canvas.arc(
            Position::CENTER,
            Length::px(track),
            Length::px(STROKE),
            Self::ARC_START,
            whole,
            Ink::White,
        );
        let share = i32::from(whole.value()) * i32::from(level.value()) / i32::from(Level::FULL.0);
        canvas.arc(
            Position::CENTER,
            Length::px(Self::ARC_RADIUS),
            Length::px(Self::ARC_THICKNESS),
            Self::ARC_START,
            Sweep::steps(share),
            Ink::White,
        );
    }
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

/// The system list, whose chosen row shows the present value of its setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SystemList<'a> {
    /// The rows that the profile gives the list, in their order.
    pub rows: &'a [SystemRow],
    pub chosen: SystemRow,
    /// The settings in effect.
    pub settings: Settings,
}

/// The words that state one value of a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Words {
    Fixed(&'static str),
    /// A percentage as its digits and the `%` character.
    Percent {
        bytes: [u8; 4],
        length: usize,
    },
}

impl Words {
    fn percent(value: u8) -> Self {
        let characters = [
            (value >= 100).then_some(b'1'),
            (value >= 10).then_some(b'0' + value / 10 % 10),
            Some(b'0' + value % 10),
            Some(b'%'),
        ];
        let mut bytes = [0; 4];
        let mut length = 0;
        for (place, character) in bytes.iter_mut().zip(characters.into_iter().flatten()) {
            *place = character;
            length += 1;
        }
        Self::Percent { bytes, length }
    }

    /// The words for the value that the settings hold for one setting.
    fn of(setting: Setting, settings: Settings) -> Self {
        match setting {
            Setting::Brightness => Self::percent(settings.brightness().value()),
            Setting::Haptics => Self::Fixed(match settings.haptics() {
                Haptics::Off => "Off",
                Haptics::Light => "Light",
                Haptics::Medium => "Medium",
                Haptics::Strong => "Strong",
            }),
            Setting::Rotation => Self::Fixed(match settings.rotation() {
                Rotation::Upright => "0 deg",
                Rotation::Quarter => "90 deg",
                Rotation::Half => "180 deg",
                Rotation::ThreeQuarter => "270 deg",
            }),
        }
    }

    fn as_str(&self) -> &str {
        match self {
            Self::Fixed(text) => text,
            Self::Percent { bytes, length } => bytes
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
        Setting::Haptics => (Icon::Vibration, "Vibration"),
        Setting::Rotation => (Icon::ScreenRotation, "Rotation"),
    };
    Entry { icon, label }
}

impl SystemList<'_> {
    const TITLE: &'static str = "System";
    /// The row that opens the pages of soft keys.
    const KEYS: Entry<'static> = Entry {
        icon: Icon::Apps,
        label: "Keys",
    };

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        let blank = Words::Fixed("");
        let mut words = [blank; SystemRows::MOST];
        let mut rows = [Row {
            entry: named(Setting::Brightness),
            value: "",
        }; SystemRows::MOST];
        for (words, listed) in words.iter_mut().zip(self.rows) {
            *words = match listed {
                SystemRow::Keys => blank,
                SystemRow::Setting(setting) => Words::of(*setting, self.settings),
            };
        }
        for ((row, listed), words) in rows.iter_mut().zip(self.rows).zip(&words) {
            *row = match listed {
                SystemRow::Keys => Row {
                    entry: Self::KEYS,
                    value: "",
                },
                SystemRow::Setting(setting) => Row {
                    entry: named(*setting),
                    value: words.as_str(),
                },
            };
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

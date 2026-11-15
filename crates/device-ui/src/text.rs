use crate::{
    canvas::{Canvas, Ink},
    geometry::{Length, Position},
    tables::{Face, Symbol, TEXT_FACES},
};

/// The fractions of a pixel that an advance counts.
const ADVANCE_UNITS: i32 = 64;
const FIRST: char = ' ';
const LAST: char = '~';
const UNKNOWN: char = '?';

/// One size and weight of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextStyle {
    Caption,
    Body,
    Title,
    Value,
}

impl TextStyle {
    /// Every style from the smallest to the largest.
    pub const ALL: [Self; 4] = [Self::Caption, Self::Body, Self::Title, Self::Value];

    const fn face(self) -> &'static Face {
        &TEXT_FACES[self as usize]
    }

    fn symbol(self, character: char) -> Symbol {
        let shown = if (FIRST..=LAST).contains(&character) {
            character
        } else {
            UNKNOWN
        };
        self.face().symbols[shown as usize - FIRST as usize]
    }

    /// The side of the em square in pixels.
    #[must_use]
    pub const fn em_px(self) -> u16 {
        self.face().em_px
    }

    /// The rows that a line needs above its baseline.
    #[must_use]
    pub const fn ascent(self) -> u16 {
        self.face().ascent
    }

    /// The rows that a line needs below its baseline.
    #[must_use]
    pub const fn descent(self) -> u16 {
        self.face().descent
    }

    /// The columns that a text takes.
    #[must_use]
    pub fn width(self, text: &str) -> u16 {
        let units: u32 = text
            .chars()
            .map(|character| u32::from(self.symbol(character).advance))
            .sum();
        u16::try_from(units.div_ceil(ADVANCE_UNITS.unsigned_abs())).unwrap_or(u16::MAX)
    }
}

/// Which part of a text sits on the position that it is written at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Middle,
    End,
}

/// The pixel that holds a coordinate.
const fn pixel(length: Length) -> i32 {
    (length.units() + Length::UNITS / 2).div_euclid(Length::UNITS)
}

impl Canvas<'_> {
    /// Writes one line whose baseline passes through `at`.
    ///
    /// A character outside the printable basic set shows as a question mark.
    pub fn text(&mut self, style: TextStyle, text: &str, at: Position, align: Align, ink: Ink) {
        let width = i32::from(style.width(text));
        let start = pixel(at.x)
            - match align {
                Align::Start => 0,
                Align::Middle => width / 2,
                Align::End => width,
            };
        let baseline = pixel(at.y);
        let mut pen = 0;
        for character in text.chars() {
            let symbol = style.symbol(character);
            let left = start + (pen + ADVANCE_UNITS / 2).div_euclid(ADVANCE_UNITS);
            self.stamp(
                symbol.coverage(),
                usize::from(symbol.width),
                left.saturating_add(i32::from(symbol.left)),
                baseline.saturating_add(i32::from(symbol.top)),
                ink,
            );
            pen += i32::from(symbol.advance);
        }
    }

    /// Lays ink through a coverage table whose rows hold `width` columns.
    pub(crate) fn stamp(&mut self, coverage: &[u8], width: usize, left: i32, top: i32, ink: Ink) {
        if width == 0 {
            return;
        }
        for (row, line) in (0_i32..).zip(coverage.chunks_exact(width)) {
            for (column, level) in (0_i32..).zip(line) {
                if *level != 0 {
                    self.blend(
                        left.saturating_add(column),
                        top.saturating_add(row),
                        ink,
                        *level,
                    );
                }
            }
        }
    }
}

use core::ops::Range;

use device_core::{
    input::contact::{Panel, Point},
    settings::Rotation,
    shift::Shift,
};

/// The round panel that the canvas draws on.
pub const PANEL: Panel = device_core::layout::PANEL;
/// The pixels along one side of the square that holds the round panel.
pub const SIDE: u16 = PANEL.diameter;
/// The bytes of one frame, one luminance byte per pixel in row order.
pub const PIXELS: usize = SIDE as usize * SIDE as usize;

const STARTS: [u16; SIDE as usize] = starts();

/// Finds the first column of each row that lies on the round panel.
const fn starts() -> [u16; SIDE as usize] {
    let mut starts = [0; SIDE as usize];
    let mut y = 0;
    while y < SIDE {
        let mut x = 0;
        while x < SIDE && !PANEL.contains(Point { x, y }) {
            x += 1;
        }
        starts[y as usize] = x;
        y += 1;
    }
    starts
}

/// One of the two authored tones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Black,
    White,
}

impl Ink {
    const fn luminance(self) -> u8 {
        match self {
            Self::Black => 0,
            Self::White => u8::MAX,
        }
    }

    /// Lays the ink over a pixel by a coverage from 0 to 255 and rounds to the nearest luminance.
    const fn over(self, pixel: u8, coverage: u8) -> u8 {
        let full = u8::MAX as i32;
        let change = (self.luminance() as i32 - pixel as i32) * coverage as i32;
        let rounded = if change < 0 {
            (change - full / 2) / full
        } else {
            (change + full / 2) / full
        };
        (pixel as i32 + rounded) as u8
    }
}

const PANEL_PIXELS: [u16; 256] = panel_pixels();

/// Expands each luminance to five bits of red and blue and to the six bits of green that repeat them.
const fn panel_pixels() -> [u16; 256] {
    let mut table = [0; 256];
    let mut luminance = 0;
    while luminance < table.len() {
        let five = (luminance >> 3) as u16;
        let six = (five << 1) | (five >> 4);
        table[luminance] = (five << 11) | (six << 5) | five;
        luminance += 1;
    }
    table
}

/// The 16-bit pixel that shows a luminance with equal red, green, and blue.
///
/// Green follows the five bits of red and blue, so no step of gray takes a tint.
#[must_use]
pub const fn panel_pixel(luminance: u8) -> u16 {
    PANEL_PIXELS[luminance as usize]
}

/// The columns of a row that lie on the round panel, which mirror around its middle.
#[must_use]
pub const fn span(row: u16) -> Range<u16> {
    if row < SIDE {
        let start = STARTS[row as usize];
        start..SIDE - start
    } else {
        0..0
    }
}

/// The panel pixel that an offset brings to a panel pixel, or none from past the frame.
fn moved(shown: Point, shift: Shift) -> Option<Point> {
    let from = |at: u16, by: i8| {
        u16::try_from(i32::from(at) - i32::from(by))
            .ok()
            .filter(|from| *from < SIDE)
    };
    Some(Point {
        x: from(shown.x, shift.x())?,
        y: from(shown.y, shift.y())?,
    })
}

/// A frame that takes ink on the round panel alone.
#[derive(Debug)]
pub struct Canvas<'a> {
    pixels: &'a mut [u8; PIXELS],
    /// A text lost its end to its width.
    cut: bool,
}

impl<'a> Canvas<'a> {
    /// Takes a frame and paints it black.
    pub fn new(pixels: &'a mut [u8; PIXELS]) -> Self {
        pixels.fill(0);
        Self { pixels, cut: false }
    }

    #[must_use]
    pub const fn pixels(&self) -> &[u8; PIXELS] {
        self.pixels
    }

    /// Reports whether a text lost its end, because no style held the whole text within its width.
    #[must_use]
    pub const fn cut(&self) -> bool {
        self.cut
    }

    /// Records that a text lost its end to its width.
    pub(crate) const fn mark_cut(&mut self) {
        self.cut = true;
    }

    /// The frame as the panel takes it, one 16-bit pixel per luminance byte in row order.
    pub fn panel_pixels(&self) -> impl Iterator<Item = u16> + '_ {
        self.pixels.iter().map(|luminance| panel_pixel(*luminance))
    }

    /// The frame as the panel takes it when the content turns by a rotation and moves by an offset, in the row order of the panel.
    ///
    /// The offset moves the turned content in panel space, and a pixel past the round edge or uncovered by the offset stays black.
    pub fn turned_pixels(
        &self,
        rotation: Rotation,
        shift: Shift,
    ) -> impl Iterator<Item = u16> + '_ {
        (0..SIDE)
            .flat_map(|y| (0..SIDE).map(move |x| Point { x, y }))
            .map(move |shown| {
                let luminance = if span(shown.y).contains(&shown.x) {
                    moved(shown, shift)
                        .map(|from| rotation.to_content(from, PANEL))
                        .and_then(|content| self.luminance(content.x, content.y))
                } else {
                    None
                };
                panel_pixel(luminance.unwrap_or(0))
            })
    }

    /// The luminance of a pixel from black at 0 to white at 255, or `None` outside the square.
    #[must_use]
    pub fn luminance(&self, x: u16, y: u16) -> Option<u8> {
        if x < SIDE {
            self.pixels
                .get(usize::from(y) * usize::from(SIDE) + usize::from(x))
                .copied()
        } else {
            None
        }
    }

    /// Paints the whole round panel.
    pub fn fill(&mut self, ink: Ink) {
        for (row, pixels) in (0..SIDE).zip(self.pixels.chunks_exact_mut(usize::from(SIDE))) {
            let span = span(row);
            if let Some(lit) = pixels.get_mut(usize::from(span.start)..usize::from(span.end)) {
                lit.fill(ink.luminance());
            }
        }
    }

    /// Lays ink over a pixel by a coverage from 0 to 255, unless the pixel lies off the round panel.
    pub fn blend(&mut self, x: i32, y: i32, ink: Ink, coverage: u8) {
        let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
            return;
        };
        if !span(y).contains(&x) {
            return;
        }
        let index = usize::from(y) * usize::from(SIDE) + usize::from(x);
        if let Some(pixel) = self.pixels.get_mut(index) {
            *pixel = ink.over(*pixel, coverage);
        }
    }
}

use crate::{
    angle::Angle,
    input::{
        contact::{Panel, Point},
        target::Target,
    },
};

/// The round panel of the device.
pub const PANEL: Panel = Panel { diameter: 466 };
/// The most places around the ring.
pub const RING_SLOTS: usize = 8;
/// The most cells of the key grid.
pub const GRID_CELLS: usize = 6;
/// The rows of a list that show at once.
pub const LIST_ROWS: usize = 3;

/// The middle of the panel, where four pixels meet.
const MIDDLE: u16 = PANEL.diameter / 2;
/// The distance from the middle of the panel to the middle of a ring place.
const RING_RADIUS: i32 = 165;
const RING_PLACE_RADIUS: u16 = Target::SHORTEST_SIDE / 2;
/// The distance between the tops of two rows of targets.
const ROW_PITCH: u16 = Target::SHORTEST_SIDE + Target::GAP;
const ROW_TOPS: [u16; 3] = [
    MIDDLE - Target::SHORTEST_SIDE / 2 - ROW_PITCH,
    MIDDLE - Target::SHORTEST_SIDE / 2,
    MIDDLE - Target::SHORTEST_SIDE / 2 + ROW_PITCH,
];
const CELL_WIDTH: u16 = 150;
const OUTER_ROW_WIDTH: u16 = 330;
const MIDDLE_ROW_WIDTH: u16 = 400;

/// The target in the middle of the ring.
pub const RING_CENTER: Target = Target::Disc {
    center: Point {
        x: MIDDLE,
        y: MIDDLE,
    },
    radius: 100,
};

/// The rows of a list from the top, with the chosen row in the middle.
pub const LIST: [Target; LIST_ROWS] = [
    row(ROW_TOPS[0], OUTER_ROW_WIDTH),
    row(ROW_TOPS[1], MIDDLE_ROW_WIDTH),
    row(ROW_TOPS[2], OUTER_ROW_WIDTH),
];

const fn row(top: u16, width: u16) -> Target {
    Target::Box {
        left: MIDDLE - width / 2,
        top,
        width,
        height: Target::SHORTEST_SIDE,
    }
}

/// The places of the rows that a list of `count` rows shows around its chosen row.
///
/// The place over the chosen row stays empty at the first row, and the place under it at the last row.
/// A chosen row past the last one counts as the last one.
#[must_use]
pub const fn list(count: usize, chosen: usize) -> [Option<Target>; LIST_ROWS] {
    if count == 0 {
        return [None; LIST_ROWS];
    }
    let chosen = if chosen < count { chosen } else { count - 1 };
    let [above, middle, below] = LIST;
    [
        if chosen > 0 { Some(above) } else { None },
        Some(middle),
        if chosen + 1 < count {
            Some(below)
        } else {
            None
        },
    ]
}

/// The pixel whose middle lies nearest to a place at `offset` from the middle of the panel.
///
/// The offset counts in units of [`Angle::UNIT`] per pixel, and a tie goes to the pixel nearer the middle.
#[must_use]
pub const fn pixel_at(offset: i32) -> u16 {
    let doubled = PANEL.diameter as i32 + 2 * offset / Angle::UNIT;
    let pixel = if doubled % 2 == 0 && doubled > PANEL.diameter as i32 {
        doubled / 2 - 1
    } else {
        doubled.div_euclid(2)
    };
    pixel as u16
}

/// The places of up to eight items around the panel, clockwise from the top.
#[must_use]
pub fn ring(count: usize) -> [Option<Target>; RING_SLOTS] {
    let shown = count.min(RING_SLOTS);
    let mut places = [None; RING_SLOTS];
    for (index, place) in places.iter_mut().enumerate().take(shown) {
        let steps = Angle::TURN as usize * index / shown;
        let (across, down) = Angle::steps(steps as i32).direction();
        *place = Some(Target::Disc {
            center: Point {
                x: pixel_at(RING_RADIUS * across),
                y: pixel_at(RING_RADIUS * down),
            },
            radius: RING_PLACE_RADIUS,
        });
    }
    places
}

/// The cells of up to six keys in two columns, row by row from the top left.
#[must_use]
pub fn grid(count: usize) -> [Option<Target>; GRID_CELLS] {
    let lefts = [
        MIDDLE - Target::GAP / 2 - CELL_WIDTH,
        MIDDLE + Target::GAP / 2,
    ];
    let mut cells = [None; GRID_CELLS];
    for (index, cell) in cells.iter_mut().enumerate().take(count) {
        *cell = Some(Target::Box {
            left: lefts[index % 2],
            top: ROW_TOPS[index / 2],
            width: CELL_WIDTH,
            height: Target::SHORTEST_SIDE,
        });
    }
    cells
}

/// The cells of a page of soft keys.
///
/// The keys fill the cells in order from the top left, five at most.
/// The sixth cell holds the key that opens the next page when the profile has one.
#[must_use]
pub fn page(keys: usize, more: bool) -> [Option<Target>; GRID_CELLS] {
    let last = GRID_CELLS - 1;
    let full = grid(GRID_CELLS);
    let mut cells = [None; GRID_CELLS];
    for (cell, held) in cells.iter_mut().zip(full).take(keys.min(last)) {
        *cell = held;
    }
    if more {
        cells[last] = full[last];
    }
    cells
}

/// The index of the first target that holds the pixel.
#[must_use]
pub fn hit(targets: &[Option<Target>], point: Point) -> Option<usize> {
    targets
        .iter()
        .position(|target| target.is_some_and(|target| target.contains(point)))
}

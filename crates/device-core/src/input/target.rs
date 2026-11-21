use crate::input::contact::{Panel, Point};

/// A region of the panel that one contact can choose.
///
/// The interface draws a target from the same value that the hit test reads, so the two can't differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The pixels whose middles lie within `radius` of the middle of `center`.
    Disc { center: Point, radius: u16 },
    /// The pixels from `left` and `top` through `width` columns and `height` rows.
    Box {
        left: u16,
        top: u16,
        width: u16,
        height: u16,
    },
}

impl Target {
    /// The shortest side of a target, which is about 9 mm on the panel.
    pub const SHORTEST_SIDE: u16 = 96;
    /// The space between two targets, which is about 1.3 mm on the panel.
    pub const GAP: u16 = 14;

    /// Reports whether the pixel belongs to the target.
    #[must_use]
    pub const fn contains(self, point: Point) -> bool {
        match self {
            Self::Disc { center, radius } => {
                let across = point.x as i64 - center.x as i64;
                let down = point.y as i64 - center.y as i64;
                across * across + down * down <= radius as i64 * radius as i64
            }
            Self::Box {
                left,
                top,
                width,
                height,
            } => {
                let across = point.x as u32;
                let down = point.y as u32;
                across >= left as u32
                    && across < left as u32 + width as u32
                    && down >= top as u32
                    && down < top as u32 + height as u32
            }
        }
    }

    /// The length of the shortest side, which is the diameter of a disc.
    #[must_use]
    pub const fn shortest_side(self) -> u16 {
        match self {
            Self::Disc { radius, .. } => radius.saturating_mul(2),
            Self::Box { width, height, .. } => {
                if width < height {
                    width
                } else {
                    height
                }
            }
        }
    }

    /// Reports whether every pixel of the target lies on the round panel.
    #[must_use]
    pub fn lies_on(self, panel: Panel) -> bool {
        match self {
            Self::Disc { center, radius } => {
                let reach = i64::from(radius);
                let (x, y) = (i64::from(center.x), i64::from(center.y));
                // Each row mirrors the row as far on the other side of the middle, so each quarter needs a look of its own.
                (0..=reach).all(|down| {
                    let across = (reach * reach - down * down).isqrt();
                    on(panel, x - across, y - down)
                        && on(panel, x + across, y - down)
                        && on(panel, x - across, y + down)
                        && on(panel, x + across, y + down)
                })
            }
            Self::Box {
                left,
                top,
                width,
                height,
            } => {
                if width == 0 || height == 0 {
                    return true;
                }
                let (left, top) = (left as i64, top as i64);
                let (right, bottom) = (left + width as i64 - 1, top + height as i64 - 1);
                on(panel, left, top)
                    && on(panel, right, top)
                    && on(panel, left, bottom)
                    && on(panel, right, bottom)
            }
        }
    }
}

/// Reports whether a pixel with any coordinates lies on the panel.
const fn on(panel: Panel, x: i64, y: i64) -> bool {
    x >= 0
        && y >= 0
        && x <= u16::MAX as i64
        && y <= u16::MAX as i64
        && panel.contains(Point {
            x: x as u16,
            y: y as u16,
        })
}

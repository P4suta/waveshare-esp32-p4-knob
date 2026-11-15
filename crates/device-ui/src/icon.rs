use crate::{
    canvas::{Canvas, Ink},
    geometry::{Length, Position},
    tables,
};

/// The core owns the icons, and the pinned outlines draw each one in the order of its list.
pub use device_core::icon::Icon;

/// A side of the square that an icon fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconSize {
    Small,
    Large,
}

impl IconSize {
    pub const ALL: [Self; 2] = [Self::Small, Self::Large];

    /// The side of the square in pixels.
    #[must_use]
    pub const fn px(self) -> u16 {
        match self {
            Self::Small => 56,
            Self::Large => 112,
        }
    }
}

impl Canvas<'_> {
    /// Draws an icon in the square around `center`.
    pub fn icon(&mut self, icon: Icon, size: IconSize, center: Position, ink: Ink) {
        let side = size.px();
        let half = Length::px(i32::from(side) / 2).units();
        let corner =
            |middle: Length| (middle.units() - half + Length::UNITS / 2).div_euclid(Length::UNITS);
        self.stamp(
            tables::icon(icon, size),
            usize::from(side),
            corner(center.x),
            corner(center.y),
            ink,
        );
    }
}

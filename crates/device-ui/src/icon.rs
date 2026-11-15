use crate::{
    canvas::{Canvas, Ink},
    geometry::{Length, Position},
    tables,
};

macro_rules! icons {
    ($($name:ident),+ $(,)?) => {
        /// A drawing from the pinned icon outlines, in the order of the icon table.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Icon {
            $($name),+
        }

        impl Icon {
            /// Every icon in table order.
            pub const ALL: [Self; [$(Self::$name),+].len()] = [$(Self::$name),+];

            /// The name that the icon table gives the drawing.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$name => stringify!($name)),+
                }
            }
        }
    };
}

icons! {
    ArrowBack,
    BatteryFull,
    Bedtime,
    Bluetooth,
    Check,
    ContentCopy,
    ContentPaste,
    Info,
    Keyboard,
    LightMode,
    Lock,
    MicOff,
    PlayPause,
    Redo,
    ScreenRotation,
    Settings,
    SwapVert,
    Timer,
    Undo,
    Usb,
    Vibration,
    VolumeUp,
    Wifi,
}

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

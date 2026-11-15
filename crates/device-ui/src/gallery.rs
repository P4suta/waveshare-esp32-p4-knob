//! Sample frames for review by eye and for the recorded digests.

use crate::{
    canvas::{Canvas, Ink},
    geometry::{Angle, Length, Position, Rectangle, Sweep},
    icon::{Icon, IconSize},
    text::{Align, TextStyle},
};

/// One named frame.
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub name: &'static str,
    pub draw: fn(&mut Canvas<'_>),
}

/// Every sample in the order of its export.
pub const SAMPLES: [Sample; 3] = [
    Sample {
        name: "shapes",
        draw: shapes,
    },
    Sample {
        name: "text",
        draw: text,
    },
    Sample {
        name: "icons",
        draw: icons,
    },
];

fn shapes(canvas: &mut Canvas<'_>) {
    canvas.ring(Position::CENTER, Length::px(230), Length::px(6), Ink::White);
    canvas.arc(
        Position::CENTER,
        Length::px(214),
        Length::px(20),
        Angle::degrees(225),
        Sweep::degrees(180),
        Ink::White,
    );
    canvas.disc(Position::px(150, 170), Length::px(48), Ink::White);
    canvas.disc(Position::px(150, 170), Length::px(30), Ink::Black);
    canvas.rounded_rectangle(
        Rectangle {
            left: Length::px(220),
            top: Length::px(122),
            width: Length::px(150),
            height: Length::px(96),
        },
        Length::px(24),
        Ink::White,
    );
    canvas.capsule(
        Position::px(110, 300),
        Position::px(356, 300),
        Length::px(28),
        Ink::White,
    );
    canvas.capsule(
        Position::px(150, 350),
        Position::px(316, 390),
        Length::px(6),
        Ink::White,
    );
}

fn text(canvas: &mut Canvas<'_>) {
    let lines = [
        (TextStyle::Caption, 96, "Caption 28: 0123456789"),
        (TextStyle::Body, 146, "Body 36: Scroll"),
        (TextStyle::Title, 210, "Title 48: Media"),
        (TextStyle::Value, 330, "12:45"),
        (TextStyle::Caption, 390, "Volume ~ {quick} #7"),
    ];
    for (style, baseline, line) in lines {
        canvas.text(
            style,
            line,
            Position::px(233, baseline),
            Align::Middle,
            Ink::White,
        );
    }
}

fn icons(canvas: &mut Canvas<'_>) {
    const COLUMNS: i32 = 5;
    const PITCH: i32 = 68;
    for (index, icon) in (0_i32..).zip(Icon::ALL) {
        let (column, row) = (index % COLUMNS, index / COLUMNS);
        canvas.icon(
            icon,
            IconSize::Small,
            Position::px(97 + column * PITCH, 80 + row * PITCH),
            Ink::White,
        );
    }
    canvas.icon(
        Icon::VolumeUp,
        IconSize::Large,
        Position::px(330, 372),
        Ink::White,
    );
}

use device_ui::{
    canvas::Ink,
    geometry::Position,
    icon::{Icon, IconSize},
};

use crate::support::{Frame, area, at, every_pixel, painted};

fn drawn(icon: Icon, size: IconSize, center: Position) -> Vec<u8> {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.icon(icon, size, center, Ink::White);
    canvas.pixels().to_vec()
}

#[test]
fn the_icons_keep_the_order_and_the_names_of_the_pinned_files() {
    let names: Vec<&str> = Icon::ALL.iter().map(|icon| icon.name()).collect();
    assert_eq!(
        names,
        [
            "Alarm",
            "Apps",
            "ArrowBack",
            "ArrowForward",
            "BatteryFull",
            "Bedtime",
            "Bluetooth",
            "Build",
            "Check",
            "ContentCopy",
            "ContentCut",
            "ContentPaste",
            "DisplaySettings",
            "HourglassTop",
            "Info",
            "Keyboard",
            "KeyboardDoubleArrowLeft",
            "KeyboardDoubleArrowRight",
            "LightMode",
            "Lock",
            "Mic",
            "MicOff",
            "PlayPause",
            "Redo",
            "Schedule",
            "ScreenRotation",
            "SdCard",
            "Settings",
            "Speed",
            "SwapHoriz",
            "SwapVert",
            "Tab",
            "Target",
            "Timer",
            "Undo",
            "Usb",
            "Vibration",
            "VolumeUp",
            "Wifi",
            "ZoomIn",
        ]
    );
    assert_eq!(IconSize::ALL.map(IconSize::px), [56, 112]);
}

#[test]
fn every_icon_draws_inside_the_square_around_its_center() {
    for size in IconSize::ALL {
        let half = size.px() / 2;
        for icon in Icon::ALL {
            let mut frame = Frame::new();
            let mut canvas = frame.canvas();
            canvas.icon(icon, size, Position::px(200, 260), Ink::White);
            let found = painted(&canvas, 0);
            let Some(found) = found else {
                unreachable!("{icon:?} drew nothing");
            };
            assert!(
                found.left >= 200 - half && found.right <= 200 + half,
                "{icon:?} {found:?}"
            );
            assert!(
                found.top >= 260 - half && found.bottom <= 260 + half,
                "{icon:?} {found:?}"
            );
            let side = f64::from(size.px());
            let share = area(&canvas) / (side * side);
            assert!((0.04..0.75).contains(&share), "{icon:?} covers {share:.2}");
            assert!(canvas.pixels().contains(&255), "{icon:?}");
        }
    }
}

#[test]
fn no_two_icons_draw_the_same_pixels() {
    let frames: Vec<Vec<u8>> = Icon::ALL
        .iter()
        .map(|icon| drawn(*icon, IconSize::Small, Position::CENTER))
        .collect();
    for (index, frame) in frames.iter().enumerate() {
        for other in &frames[index + 1..] {
            assert!(
                frame != other,
                "{:?} repeats another icon",
                Icon::ALL[index]
            );
        }
    }
}

#[test]
fn the_large_icon_is_the_small_one_at_twice_the_side() {
    for icon in [Icon::VolumeUp, Icon::Settings, Icon::Check] {
        let ink = |size: IconSize| -> f64 {
            drawn(icon, size, Position::CENTER)
                .iter()
                .map(|pixel| f64::from(*pixel) / 255.0)
                .sum()
        };
        let ratio = ink(IconSize::Large) / ink(IconSize::Small);
        assert!((3.9..4.1).contains(&ratio), "{icon:?} {ratio:.3}");
    }
}

#[test]
fn an_icon_off_the_round_panel_stays_off_it() {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    for (x, y) in [
        (30, 30),
        (-9_000, 233),
        (9_000, 233),
        (233, 9_000),
        (440, 440),
    ] {
        canvas.icon(Icon::Wifi, IconSize::Large, Position::px(x, y), Ink::White);
    }
    for (x, y, inside) in every_pixel() {
        assert!(at(&canvas, x, y) == 0 || inside, "{x}, {y}");
    }
}

#[test]
fn black_ink_draws_an_icon_on_a_white_ground() {
    let white = drawn(Icon::Lock, IconSize::Large, Position::CENTER);
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.fill(Ink::White);
    canvas.icon(Icon::Lock, IconSize::Large, Position::CENTER, Ink::Black);
    for (x, y, inside) in every_pixel() {
        let expected = if inside {
            255 - white[usize::from(y) * 466 + usize::from(x)]
        } else {
            0
        };
        assert_eq!(at(&canvas, x, y), expected, "{x}, {y}");
    }
}

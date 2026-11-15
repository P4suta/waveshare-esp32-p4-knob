use device_ui::canvas::{Ink, PIXELS, SIDE, span};

use crate::support::{Frame, at, every_pixel};

const CENTER: i32 = 233;

#[test]
fn a_new_canvas_is_black() {
    let mut frame = Frame::new();
    let canvas = frame.canvas();
    assert_eq!(canvas.pixels().len(), PIXELS);
    assert!(canvas.pixels().iter().all(|pixel| *pixel == 0));
}

#[test]
fn a_pixel_outside_the_square_has_no_luminance() {
    let mut frame = Frame::new();
    let canvas = frame.canvas();
    assert_eq!(canvas.luminance(0, 0), Some(0));
    assert_eq!(canvas.luminance(SIDE - 1, SIDE - 1), Some(0));
    assert_eq!(canvas.luminance(SIDE, 0), None);
    assert_eq!(canvas.luminance(0, SIDE), None);
}

#[test]
fn the_span_of_each_row_holds_the_pixels_of_the_round_panel() {
    for (x, y, inside) in every_pixel() {
        assert_eq!(span(y).contains(&x), inside, "pixel {x}, {y}");
    }
    assert_eq!(span(0), 218..248);
    assert_eq!(span(232), 0..SIDE);
    assert_eq!(span(233), 0..SIDE);
    assert_eq!(span(SIDE - 1), 218..248);
    assert_eq!(span(SIDE), 0..0);
}

#[test]
fn filling_paints_the_round_panel_and_nothing_else() {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.fill(Ink::White);
    for (x, y, inside) in every_pixel() {
        assert_eq!(at(&canvas, x, y), if inside { 255 } else { 0 }, "{x}, {y}");
    }
    canvas.fill(Ink::Black);
    assert!(canvas.pixels().iter().all(|pixel| *pixel == 0));
}

#[test]
fn full_coverage_replaces_a_pixel_and_no_coverage_keeps_it() {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.blend(CENTER, CENTER, Ink::White, 0);
    assert_eq!(at(&canvas, 233, 233), 0);
    canvas.blend(CENTER, CENTER, Ink::White, 255);
    assert_eq!(at(&canvas, 233, 233), 255);
    canvas.blend(CENTER, CENTER, Ink::Black, 0);
    assert_eq!(at(&canvas, 233, 233), 255);
    canvas.blend(CENTER, CENTER, Ink::Black, 255);
    assert_eq!(at(&canvas, 233, 233), 0);
    assert_eq!(
        canvas.pixels().iter().filter(|pixel| **pixel != 0).count(),
        0
    );
}

#[test]
fn partial_coverage_mixes_the_ink_with_the_pixel() {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    for (coverage, mixed) in [(1, 1), (64, 64), (128, 128), (254, 254)] {
        canvas.blend(CENTER, CENTER, Ink::Black, 255);
        canvas.blend(CENTER, CENTER, Ink::White, coverage);
        assert_eq!(at(&canvas, 233, 233), mixed, "white by {coverage}");
        canvas.blend(CENTER, CENTER, Ink::White, 255);
        canvas.blend(CENTER, CENTER, Ink::Black, coverage);
        assert_eq!(at(&canvas, 233, 233), 255 - mixed, "black by {coverage}");
    }
    canvas.blend(CENTER, CENTER, Ink::Black, 255);
    canvas.blend(CENTER, CENTER, Ink::White, 128);
    canvas.blend(CENTER, CENTER, Ink::White, 128);
    assert_eq!(at(&canvas, 233, 233), 192);
}

#[test]
fn no_blend_changes_a_pixel_off_the_round_panel() {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    let side = i32::from(SIDE);
    for y in -3..side + 3 {
        for x in -3..side + 3 {
            canvas.blend(x, y, Ink::White, 255);
        }
    }
    for (x, y, inside) in every_pixel() {
        assert_eq!(at(&canvas, x, y), if inside { 255 } else { 0 }, "{x}, {y}");
    }
    for place in [i32::MIN, -1, side, i32::MAX] {
        canvas.blend(place, CENTER, Ink::Black, 255);
        canvas.blend(CENTER, place, Ink::Black, 255);
    }
    assert_eq!(
        canvas
            .pixels()
            .iter()
            .filter(|pixel| **pixel == 255)
            .count(),
        every_pixel().filter(|(_, _, inside)| *inside).count()
    );
}

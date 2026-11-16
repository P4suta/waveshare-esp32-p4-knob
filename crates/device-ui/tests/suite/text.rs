use device_ui::{
    canvas::Ink,
    geometry::Position,
    text::{Align, TextStyle},
};

use crate::support::{Frame, Painted, area, at, every_pixel, painted};

const BASELINE: i32 = 233;

fn written(style: TextStyle, text: &str, x: i32, align: Align) -> Option<Painted> {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.text(style, text, Position::px(x, BASELINE), align, Ink::White);
    painted(&canvas, 0)
}

fn pixels(style: TextStyle, text: &str) -> Vec<u8> {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.text(
        style,
        text,
        Position::px(120, BASELINE),
        Align::Start,
        Ink::White,
    );
    canvas.pixels().to_vec()
}

#[test]
fn each_style_states_its_size_and_its_line() {
    let sizes: Vec<u16> = TextStyle::ALL.iter().map(|style| style.em_px()).collect();
    assert_eq!(sizes, [28, 36, 48, 112]);
    for style in TextStyle::ALL {
        let (em, ascent, descent) = (style.em_px(), style.ascent(), style.descent());
        assert!(
            ascent * 100 >= em * 85 && ascent <= em,
            "{style:?} {ascent}"
        );
        assert!(
            descent * 100 >= em * 20 && descent * 100 <= em * 30,
            "{style:?} {descent}"
        );
    }
}

#[test]
fn the_width_of_a_text_adds_the_advances_of_its_characters() {
    for style in TextStyle::ALL {
        assert_eq!(style.width(""), 0);
        let whole = style.width("Volume");
        let parts = style.width("Vol") + style.width("ume");
        assert!(whole > style.width("Vol"));
        assert!(whole.abs_diff(parts) <= 1, "{style:?} {whole} {parts}");
        assert!(style.width("W") > style.width("i"));
        assert!(style.width(" ") > 0);
    }
    assert!(TextStyle::Value.width("12:45") > 3 * TextStyle::Caption.width("12:45"));
}

#[test]
fn digits_take_one_width_in_every_style() {
    for style in TextStyle::ALL {
        let zero = style.width("0000");
        for digit in ["1111", "4444", "7777", "9999"] {
            assert_eq!(style.width(digit), zero, "{style:?} {digit}");
        }
    }
}

#[test]
fn a_capital_starts_at_the_pen_and_stands_on_the_baseline() {
    for style in TextStyle::ALL {
        let found = written(style, "H", 120, Align::Start);
        let Some(found) = found else {
            unreachable!("{style:?} wrote nothing");
        };
        let (width, ascent) = (i32::from(style.width("H")), i32::from(style.ascent()));
        assert!(
            (0..=i32::from(style.em_px()) / 8).contains(&(i32::from(found.left) - 120)),
            "{style:?} {found:?}"
        );
        assert!(i32::from(found.right) <= 120 + width, "{style:?} {found:?}");
        assert_eq!(i32::from(found.bottom), BASELINE, "{style:?}");
        assert!(
            i32::from(found.top) >= BASELINE - ascent,
            "{style:?} {found:?}"
        );
        let capital = i32::from(found.bottom - found.top);
        let em = i32::from(style.em_px());
        assert!(
            capital * 100 >= em * 68 && capital * 100 <= em * 75,
            "{style:?} {capital}"
        );
    }
}

#[test]
fn a_descender_reaches_below_the_baseline() {
    for style in TextStyle::ALL {
        let found = written(style, "g", 120, Align::Start);
        let below = found.map(|found| i32::from(found.bottom) - BASELINE);
        let descent = i32::from(style.descent());
        assert!(
            below.is_some_and(|below| below > 0 && below <= descent),
            "{style:?} {below:?}"
        );
    }
}

#[test]
fn a_stem_takes_full_ink_and_the_ground_takes_none() {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.text(
        TextStyle::Value,
        "H",
        Position::px(180, BASELINE),
        Align::Start,
        Ink::White,
    );
    let found = painted(&canvas, 0).unwrap_or_else(|| unreachable!("the capital wrote nothing"));
    let middle_row = (found.top + found.bottom) / 2;
    let quarter_row = found.top + (found.bottom - found.top) / 4;
    assert_eq!(at(&canvas, found.left + 4, quarter_row), 255);
    assert_eq!(at(&canvas, (found.left + found.right) / 2, quarter_row), 0);
    assert_eq!(at(&canvas, (found.left + found.right) / 2, middle_row), 255);
    assert!(area(&canvas) > 1_500.0);
}

#[test]
fn the_alignment_places_the_start_the_middle_or_the_end_on_the_position() {
    for style in TextStyle::ALL {
        let width = i32::from(style.width("42"));
        let boxes =
            [Align::Start, Align::Middle, Align::End].map(|align| written(style, "42", 233, align));
        let [Some(start), Some(middle), Some(end)] = boxes else {
            unreachable!("{style:?} wrote nothing");
        };
        assert_eq!(
            i32::from(start.left) - i32::from(end.left),
            width,
            "{style:?}"
        );
        assert_eq!(
            i32::from(start.left) - i32::from(middle.left),
            width / 2,
            "{style:?}"
        );
        assert_eq!((start.top, start.bottom), (end.top, end.bottom));
        assert!(i32::from(end.right) <= 233, "{style:?} {end:?}");
        assert!(i32::from(start.left) >= 233, "{style:?} {start:?}");
    }
}

#[test]
fn text_off_the_round_panel_stays_off_it() {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    for (x, y) in [
        (0, 30),
        (-4_000, 233),
        (4_000, 233),
        (233, -4_000),
        (400, 460),
    ] {
        canvas.text(
            TextStyle::Title,
            "Volume and scroll",
            Position::px(x, y),
            Align::Start,
            Ink::White,
        );
    }
    for (x, y, inside) in every_pixel() {
        assert!(at(&canvas, x, y) == 0 || inside, "{x}, {y}");
    }
}

#[test]
fn a_character_outside_the_table_shows_as_a_question_mark() {
    let expected = pixels(TextStyle::Body, "a?b?c");
    assert_eq!(pixels(TextStyle::Body, "aéb\u{7f}c"), expected);
    assert_ne!(pixels(TextStyle::Body, "a b c"), expected);
    assert!(expected.contains(&255));
}

const LARGEST_FIRST: [TextStyle; 3] = [TextStyle::Title, TextStyle::Body, TextStyle::Caption];

fn fitted(text: &str, width: u16, align: Align) -> Vec<u8> {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.text_within(
        &LARGEST_FIRST,
        text,
        Position::px(233, BASELINE),
        align,
        width,
        Ink::White,
    );
    canvas.pixels().to_vec()
}

fn plain(style: TextStyle, text: &str, align: Align) -> Vec<u8> {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.text(style, text, Position::px(233, BASELINE), align, Ink::White);
    canvas.pixels().to_vec()
}

#[test]
fn a_canvas_reports_a_text_that_lost_its_end() {
    let text = "Diagnostics";
    let narrowest = TextStyle::Caption.width(text);
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    let write = |canvas: &mut device_ui::canvas::Canvas<'_>, width: u16| {
        canvas.text_within(
            &LARGEST_FIRST,
            text,
            Position::px(233, BASELINE),
            Align::Middle,
            width,
            Ink::White,
        );
    };
    assert!(!canvas.cut());
    write(&mut canvas, TextStyle::Title.width(text));
    write(&mut canvas, narrowest);
    canvas.text(
        TextStyle::Value,
        text,
        Position::px(233, BASELINE),
        Align::Middle,
        Ink::White,
    );
    assert!(!canvas.cut(), "a text that fits a style counted as cut");
    write(&mut canvas, narrowest - 1);
    assert!(canvas.cut(), "a text without its end has to count as cut");
    write(&mut canvas, narrowest);
    assert!(canvas.cut(), "a later text that fits forgot the cut");

    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    write(&mut canvas, 0);
    assert!(
        canvas.cut(),
        "a text that shows nothing has to count as cut"
    );
}

#[test]
fn a_text_takes_the_first_style_that_holds_all_of_it() {
    let text = "Diagnostics";
    let widths = LARGEST_FIRST.map(|style| style.width(text));
    assert!(widths[0] > widths[1] && widths[1] > widths[2]);
    for (index, style) in LARGEST_FIRST.iter().enumerate() {
        for align in [Align::Start, Align::Middle, Align::End] {
            assert!(
                fitted(text, widths[index], align) == plain(*style, text, align),
                "{style:?} {align:?}"
            );
            if index + 1 < LARGEST_FIRST.len() {
                assert!(
                    fitted(text, widths[index] - 1, align)
                        == plain(LARGEST_FIRST[index + 1], text, align),
                    "{style:?} {align:?}"
                );
            }
        }
    }
}

#[test]
fn a_text_too_wide_for_every_style_shows_its_start_and_three_periods() {
    let text = "WWWWWWWWWWWW";
    let style = TextStyle::Caption;
    for width in [150_u16, 97, 60] {
        let kept = (0..=text.len())
            .rev()
            .find(|kept| style.width(&format!("{}...", &text[..*kept])) <= width);
        let Some(kept) = kept else {
            unreachable!("three periods fit {width} columns");
        };
        assert!(kept > 0 && kept < text.len(), "{width}: {kept}");
        let shown = format!("{}...", &text[..kept]);
        for align in [Align::Start, Align::Middle, Align::End] {
            assert!(
                fitted(text, width, align) == plain(style, &shown, align),
                "{width} {align:?}"
            );
        }
    }
}

#[test]
fn a_text_never_exceeds_the_width_that_it_is_given() {
    for text in [
        "WWWWWWWWWWWW",
        "Brightness",
        "illiill",
        "a",
        "é\u{7f}ø long name",
    ] {
        for width in [0_u16, 5, 20, 21, 64, 150, 300] {
            let mut frame = Frame::new();
            let mut canvas = frame.canvas();
            canvas.text_within(
                &LARGEST_FIRST,
                text,
                Position::px(100, BASELINE),
                Align::Start,
                width,
                Ink::White,
            );
            if let Some(found) = painted(&canvas, 0) {
                assert!(found.left >= 100, "{text:?} in {width}: {found:?}");
                assert!(found.right <= 100 + width, "{text:?} in {width}: {found:?}");
            }
        }
    }
    assert!(
        fitted("Volume", 0, Align::Start)
            .iter()
            .all(|pixel| *pixel == 0)
    );
    assert!(
        fitted("Volume", 5, Align::Middle)
            .iter()
            .all(|pixel| *pixel == 0)
    );
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.text_within(
        &[],
        "Volume",
        Position::CENTER,
        Align::Middle,
        300,
        Ink::White,
    );
    assert!(painted(&canvas, 0).is_none());
}

#[test]
fn black_ink_writes_on_a_white_ground() {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.fill(Ink::White);
    canvas.text(
        TextStyle::Title,
        "Media",
        Position::CENTER,
        Align::Middle,
        Ink::Black,
    );
    let white = pixels_at_center(Ink::White);
    for (x, y, inside) in every_pixel() {
        let expected = if inside {
            255 - white[usize::from(y) * 466 + usize::from(x)]
        } else {
            0
        };
        assert_eq!(at(&canvas, x, y), expected, "{x}, {y}");
    }
}

fn pixels_at_center(ink: Ink) -> Vec<u8> {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    canvas.text(
        TextStyle::Title,
        "Media",
        Position::CENTER,
        Align::Middle,
        ink,
    );
    canvas.pixels().to_vec()
}

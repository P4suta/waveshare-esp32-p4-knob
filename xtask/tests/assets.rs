use std::{fs, io};

use xtask::assets::{
    ADVANCE_UNITS, AssetFault, FIRST_CHARACTER, Face, ICON_SIZES, LAST_CHARACTER, STYLES, Style,
    Symbol, drift, face, icon, icon_table, level, tabular, text_table, variant,
};

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../crates/device-ui/assets");
const BODY: Style = STYLES[1];

fn font() -> io::Result<Vec<u8>> {
    fs::read(format!("{ASSETS}/upstream/roboto/Roboto.ttf"))
}

fn outline(name: &str) -> io::Result<String> {
    fs::read_to_string(format!("{ASSETS}/upstream/material-symbols/{name}.svg"))
}

fn every_character() -> impl Iterator<Item = char> {
    FIRST_CHARACTER..=LAST_CHARACTER
}

fn drawing(path: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 -960 960 960\"><path d=\"{path}\"/></svg>"
    )
}

#[test]
fn a_coverage_rounds_to_the_nearest_of_256_levels() {
    for (coverage, expected) in [
        (0.0, 0),
        (1.0, 255),
        (0.5, 128),
        (0.001, 0),
        (0.002, 1),
        (0.998, 254),
        (0.999, 255),
        (-3.0, 0),
        (7.0, 255),
        (f32::NAN, 0),
        (f32::INFINITY, 255),
        (f32::NEG_INFINITY, 0),
    ] {
        assert_eq!(level(coverage), expected, "{coverage}");
    }
}

#[test]
fn digits_have_to_share_one_advance() {
    let equal: Vec<(char, u16)> = ('0'..='9').map(|digit| (digit, 1_151)).collect();
    assert_eq!(tabular("BODY", &equal), Ok(()));
    assert_eq!(tabular("BODY", &[]), Ok(()));
    let mut unequal = equal.clone();
    unequal[1].1 = 833;
    unequal[7].1 = 1_159;
    assert_eq!(
        tabular("BODY", &unequal),
        Err(AssetFault::UnequalDigits {
            style: "BODY",
            first: ('0', 1_151),
            other: ('1', 833)
        })
    );
}

#[test]
fn the_styles_grow_from_the_caption_to_the_value() {
    let sizes: Vec<(&str, u16)> = STYLES
        .iter()
        .map(|style| (style.name, style.em_px))
        .collect();
    assert_eq!(
        sizes,
        [("CAPTION", 28), ("BODY", 36), ("TITLE", 48), ("VALUE", 112)]
    );
    assert!(
        STYLES
            .iter()
            .all(|style| (100..=900).contains(&style.weight))
    );
    assert_eq!(ICON_SIZES, [56, 112]);
    assert_eq!((FIRST_CHARACTER, LAST_CHARACTER), (' ', '~'));
    assert_eq!(ADVANCE_UNITS, 64);
}

#[test]
fn a_face_renders_every_character_beside_the_pen() -> io::Result<()> {
    let rendered = face(&font()?, BODY, every_character()).map_err(io::Error::other)?;
    assert_eq!(rendered.style, BODY);
    assert_eq!(rendered.symbols.len(), 95);
    assert!((30..=36).contains(&rendered.ascent), "{}", rendered.ascent);
    assert!((7..=11).contains(&rendered.descent), "{}", rendered.descent);

    let symbol = |character: char| &rendered.symbols[character as usize - ' ' as usize];
    let space = symbol(' ');
    assert_eq!((space.width, space.height, space.coverage.len()), (0, 0, 0));
    assert!(space.advance > 4 * ADVANCE_UNITS);

    let capital = symbol('H');
    assert!((25..=27).contains(&capital.height), "{}", capital.height);
    assert_eq!(i32::from(capital.top), -i32::from(capital.height));
    assert!((0..=4).contains(&capital.left), "{}", capital.left);
    assert_eq!(
        capital.coverage.len(),
        usize::from(capital.width) * usize::from(capital.height)
    );
    let stem = usize::from(capital.width) * (usize::from(capital.height) / 4) + 2;
    assert_eq!(capital.coverage[stem], 255);
    let gap = usize::from(capital.width) * (usize::from(capital.height) / 4)
        + usize::from(capital.width) / 2;
    assert_eq!(capital.coverage[gap], 0);

    let descender = symbol('g');
    assert!(i32::from(descender.top) + i32::from(descender.height) > 4);
    for digit in '0'..='9' {
        assert_eq!(symbol(digit).advance, symbol('0').advance, "{digit}");
    }
    assert!(symbol('1').advance > symbol('.').advance);
    Ok(())
}

#[test]
fn a_face_renders_the_same_bytes_every_time() -> io::Result<()> {
    let bytes = font()?;
    for style in STYLES {
        assert_eq!(
            face(&bytes, style, every_character()).map_err(io::Error::other)?,
            face(&bytes, style, every_character()).map_err(io::Error::other)?
        );
    }
    Ok(())
}

#[test]
fn a_heavier_style_covers_more() -> io::Result<()> {
    let bytes = font()?;
    let ink = |weight: u16| -> io::Result<u64> {
        let style = Style {
            name: "TEST",
            em_px: 48,
            weight,
        };
        Ok(face(&bytes, style, "Hamburg".chars())
            .map_err(io::Error::other)?
            .symbols
            .iter()
            .flat_map(|symbol| &symbol.coverage)
            .map(|level| u64::from(*level))
            .sum())
    };
    assert!(ink(700)? > ink(400)? + ink(400)? / 5);
    Ok(())
}

#[test]
fn a_character_without_an_outline_is_rejected() -> io::Result<()> {
    assert_eq!(
        face(&font()?, BODY, "Aあ".chars()).err(),
        Some(AssetFault::MissingCharacter {
            style: "BODY",
            character: 'あ'
        })
    );
    Ok(())
}

#[test]
fn bytes_that_are_no_font_are_rejected() {
    assert!(matches!(
        face(b"not a font", BODY, every_character()),
        Err(AssetFault::Font(_))
    ));
}

#[test]
fn an_icon_fills_the_inside_of_its_path() -> Result<(), AssetFault> {
    let whole = icon("whole", &drawing("M0-960h960v960H0Z"), 8)?;
    assert_eq!(whole, [255; 64]);
    let left_half = icon("half", &drawing("M0-960H480V0H0Z"), 8)?;
    for (index, level) in left_half.iter().enumerate() {
        assert_eq!(*level, if index % 8 < 4 { 255 } else { 0 }, "{index}");
    }
    let edge = icon("edge", &drawing("M0-960H420V0H0Z"), 8)?;
    assert_eq!(edge[..5], [255, 255, 255, 128, 0]);
    Ok(())
}

#[test]
fn a_contour_inside_another_cuts_a_hole() -> Result<(), AssetFault> {
    let frame = icon(
        "frame",
        &drawing("M0-960H960V0H0ZM240-720V-240H720V-720Z"),
        8,
    )?;
    for row in 0..8 {
        for column in 0..8 {
            let hole = (2..6).contains(&row) && (2..6).contains(&column);
            assert_eq!(
                frame[row * 8 + column],
                if hole { 0 } else { 255 },
                "{column}, {row}"
            );
        }
    }
    Ok(())
}

#[test]
fn a_pinned_icon_renders_curves_at_each_size() -> io::Result<()> {
    let svg = outline("volume_up")?;
    for size in ICON_SIZES {
        let coverage = icon("volume_up", &svg, size).map_err(io::Error::other)?;
        assert_eq!(coverage.len(), usize::from(size) * usize::from(size));
        let inked = coverage.iter().filter(|level| **level == 255).count();
        let share = inked * 100 / coverage.len();
        assert!((10..=40).contains(&share), "{share} percent at {size}");
        assert!(coverage.iter().any(|level| (1..255).contains(level)));
        let corner = [0, usize::from(size) - 1, coverage.len() - 1];
        assert!(corner.iter().all(|index| coverage[*index] == 0));
    }
    Ok(())
}

#[test]
fn an_icon_file_needs_the_view_box_of_the_pinned_set() {
    let other = "<svg viewBox=\"0 0 24 24\"><path d=\"M0 0h24v24H0Z\"/></svg>";
    assert_eq!(
        icon("other", other, 8).err(),
        Some(AssetFault::ViewBox {
            icon: "other".to_owned()
        })
    );
    assert_eq!(
        icon("none", "<svg><path d=\"M0-960h960v960H0Z\"/></svg>", 8).err(),
        Some(AssetFault::ViewBox {
            icon: "none".to_owned()
        })
    );
}

#[test]
fn an_icon_file_needs_one_readable_path() {
    assert_eq!(
        icon("empty", "<svg viewBox=\"0 -960 960 960\"></svg>", 8).err(),
        Some(AssetFault::NoPath {
            icon: "empty".to_owned()
        })
    );
    for path in ["M0 0 X 5", "M0-960h960v", "L0 0 5 5", ""] {
        assert!(
            matches!(
                icon("broken", &drawing(path), 8),
                Err(AssetFault::Path { ref icon, .. }) if icon == "broken"
            ),
            "{path:?}"
        );
    }
}

#[test]
fn an_icon_variant_takes_its_name_from_the_file() {
    for (file, name) in [
        ("volume_up", "VolumeUp"),
        ("usb", "Usb"),
        ("battery_full", "BatteryFull"),
        ("content_copy", "ContentCopy"),
        ("a1_b2", "A1B2"),
    ] {
        assert_eq!(variant(file).as_deref(), Ok(name));
    }
    for file in [
        "",
        "_",
        "Volume",
        "volume__up",
        "_volume",
        "volume_",
        "3d",
        "volume-up",
        "volume up",
        "音量",
    ] {
        assert_eq!(
            variant(file),
            Err(AssetFault::IconName {
                icon: file.to_owned()
            }),
            "{file:?}"
        );
    }
}

#[test]
fn a_committed_table_has_to_match_a_new_generation() {
    assert_eq!(drift("text.bin", &[1, 2, 3], Some(&[1, 2, 3])), Ok(()));
    let fault = Err(AssetFault::Drift {
        file: "text.bin".to_owned(),
    });
    assert_eq!(drift("text.bin", &[1, 2, 3], Some(&[1, 2, 4])), fault);
    assert_eq!(drift("text.bin", &[1, 2, 3], Some(&[1, 2])), fault);
    assert_eq!(drift("text.bin", &[1, 2, 3], None), fault);
    assert_eq!(drift("text.bin", &[], Some(&[])), Ok(()));
}

fn symbol(advance: u16, width: u16, height: u16, left: i16, top: i16, fill: u8) -> Symbol {
    Symbol {
        advance,
        width,
        height,
        left,
        top,
        coverage: vec![fill; usize::from(width) * usize::from(height)],
    }
}

#[test]
fn the_text_table_lists_each_face_before_the_coverage() {
    let style = |name, em_px| Style {
        name,
        em_px,
        weight: 500,
    };
    let faces = [
        Face {
            style: style("SMALL", 10),
            ascent: 9,
            descent: 3,
            symbols: Vec::from([symbol(256, 0, 0, 0, 0, 0), symbol(384, 2, 3, 1, -3, 0xAA)]),
        },
        Face {
            style: style("LARGE", 300),
            ascent: 280,
            descent: 70,
            symbols: Vec::from([
                symbol(8_000, 1, 2, -1, 4, 0xBB),
                symbol(9_000, 0, 0, 0, 0, 0),
            ]),
        },
    ];
    let mut expected = Vec::from(*b"P4KT");
    expected.extend([2, 2]);
    expected.extend([10, 0, 9, 0, 3, 0]);
    expected.extend([0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    expected.extend([0x80, 1, 2, 0, 3, 0, 1, 0, 0xFD, 0xFF, 0, 0, 0, 0]);
    expected.extend([0x2C, 1, 0x18, 1, 70, 0]);
    expected.extend([0x40, 0x1F, 1, 0, 2, 0, 0xFF, 0xFF, 4, 0, 6, 0, 0, 0]);
    expected.extend([0x28, 0x23, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0]);
    expected.extend([0xAA; 6]);
    expected.extend([0xBB; 2]);
    assert_eq!(text_table(&faces), Ok(expected));
}

#[test]
fn the_faces_of_a_text_table_hold_the_same_characters() {
    let face = |count: usize| Face {
        style: BODY,
        ascent: 30,
        descent: 8,
        symbols: vec![symbol(64, 0, 0, 0, 0, 0); count],
    };
    assert_eq!(
        text_table(&[face(3), face(2)]),
        Err(AssetFault::Layout(
            "the faces hold different characters".to_owned()
        ))
    );
    assert_eq!(
        text_table(&[]),
        Err(AssetFault::Layout("no face".to_owned()))
    );
    assert!(text_table(&[face(95), face(95)]).is_ok());
    assert!(matches!(
        text_table(&[face(256)]),
        Err(AssetFault::Layout(_))
    ));
}

#[test]
fn the_icon_table_lists_sizes_and_names_before_the_coverage() {
    let icons = [
        ("Usb".to_owned(), Vec::from([vec![1; 4], vec![2; 9]])),
        ("VolumeUp".to_owned(), Vec::from([vec![3; 4], vec![4; 9]])),
    ];
    let mut expected = Vec::from(*b"P4KI");
    expected.extend([2, 2]);
    expected.extend([2, 0, 3, 0]);
    expected.push(3);
    expected.extend(*b"Usb");
    expected.push(8);
    expected.extend(*b"VolumeUp");
    expected.extend([1; 4]);
    expected.extend([3; 4]);
    expected.extend([2; 9]);
    expected.extend([4; 9]);
    assert_eq!(icon_table(&[2, 3], &icons), Ok(expected));
}

#[test]
fn every_icon_of_a_table_covers_each_size() {
    let short = [("Usb".to_owned(), Vec::from([vec![1; 4], vec![2; 8]]))];
    assert_eq!(
        icon_table(&[2, 3], &short),
        Err(AssetFault::Layout(
            "icon Usb has 8 bytes at side 3".to_owned()
        ))
    );
    let missing = [("Usb".to_owned(), Vec::from([vec![1; 4]]))];
    assert_eq!(
        icon_table(&[2, 3], &missing),
        Err(AssetFault::Layout(
            "icon Usb covers 1 of 2 sizes".to_owned()
        ))
    );
    assert_eq!(
        icon_table(&[2], &[]),
        Err(AssetFault::Layout("no icon".to_owned()))
    );
}

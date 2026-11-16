use device_core::{
    input::{contact::Point, target::Target},
    layout::{GRID_CELLS, LIST, RING_CENTER, RING_SLOTS, hit, list, page, ring},
    settings::{Haptics, KeyboardLayout, Percent, Rotation, Setting, Settings},
    system::SystemRow,
};
use device_ui::{
    canvas::Canvas,
    icon::Icon,
    screen::{Entry, KeyGrid, LayerView, Level, ListView, RingMenu, Row, SystemList, ValueList},
};

use crate::support::{Frame, at, every_pixel};

const WIDEST_NAME: &str = "WWWWWWWWWWWW";

const ENTRIES: [Entry<'static>; 8] = [
    entry(Icon::VolumeUp, "Volume"),
    entry(Icon::SwapVert, "Scroll"),
    entry(Icon::PlayPause, "Media"),
    entry(Icon::Settings, "Settings"),
    entry(Icon::Info, "Diagnostics"),
    entry(Icon::Undo, WIDEST_NAME),
    entry(Icon::Lock, "Lock"),
    entry(Icon::Timer, "Timer"),
];

const fn entry(icon: Icon, label: &'static str) -> Entry<'static> {
    Entry { icon, label }
}

fn drawn(draw: impl FnOnce(&mut Canvas<'_>)) -> Vec<u8> {
    let mut frame = Frame::new();
    let mut canvas = frame.canvas();
    draw(&mut canvas);
    canvas.pixels().to_vec()
}

fn lit(frame: &[u8], point: Point) -> u8 {
    frame[usize::from(point.y) * 466 + usize::from(point.x)]
}

/// The pixels that are more than half lit inside each target and outside all of them.
///
/// The faded edge of a shape crosses half coverage on the edge of its target.
fn ink(frame: &[u8], targets: &[Option<Target>]) -> (Vec<u32>, u32) {
    let mut inside = vec![0; targets.len()];
    let mut outside = 0;
    for (x, y, _) in every_pixel() {
        if lit(frame, Point { x, y }) > 128 {
            match hit(targets, Point { x, y }) {
                Some(index) => inside[index] += 1,
                None => outside += 1,
            }
        }
    }
    (inside, outside)
}

#[test]
fn a_level_holds_at_one_hundred_percent() {
    assert_eq!(Level::percent(0).value(), 0);
    assert_eq!(Level::percent(42).value(), 42);
    assert_eq!(Level::percent(100), Level::FULL);
    assert_eq!(Level::percent(101), Level::FULL);
    assert_eq!(Level::percent(255), Level::FULL);
}

#[test]
fn the_ring_menu_draws_each_choice_inside_its_target() {
    for count in 1..=RING_SLOTS {
        for chosen in [0, count - 1] {
            let menu = RingMenu {
                entries: &ENTRIES[..count],
                chosen,
            };
            let frame = drawn(|canvas| menu.draw(canvas));
            let mut targets = ring(count).to_vec();
            targets.push(Some(RING_CENTER));
            let (inside, outside) = ink(&frame, &targets);
            assert_eq!(outside, 0, "{count} choices, chosen {chosen}");
            for (index, pixels) in inside.iter().enumerate().take(count) {
                assert!(*pixels > 600, "choice {index} of {count} has {pixels}");
                assert_eq!(
                    *pixels > 4_000,
                    index == chosen,
                    "choice {index} of {count} has {pixels}"
                );
            }
            assert!(
                inside[RING_SLOTS] > 800,
                "the middle has {}",
                inside[RING_SLOTS]
            );
        }
    }
}

#[test]
fn the_ring_menu_names_the_chosen_entry_in_the_middle() {
    let middle = |chosen: usize| {
        let menu = RingMenu {
            entries: &ENTRIES,
            chosen,
        };
        let frame = drawn(|canvas| menu.draw(canvas));
        let center = [Some(RING_CENTER)];
        every_pixel()
            .filter(|(x, y, _)| hit(&center, Point { x: *x, y: *y }).is_some())
            .map(|(x, y, _)| lit(&frame, Point { x, y }))
            .collect::<Vec<u8>>()
    };
    assert_ne!(middle(0), middle(1));
    assert_ne!(middle(4), middle(5));
    assert_eq!(middle(2), middle(2));
}

#[test]
fn a_ring_menu_shows_at_most_eight_entries_and_a_valid_choice() {
    let nine: Vec<Entry<'_>> = ENTRIES.iter().chain(&ENTRIES[..1]).copied().collect();
    let eight = RingMenu {
        entries: &ENTRIES,
        chosen: 7,
    };
    let over = RingMenu {
        entries: &nine,
        chosen: 7,
    };
    assert!(drawn(|canvas| over.draw(canvas)) == drawn(|canvas| eight.draw(canvas)));
    let beyond = RingMenu {
        entries: &ENTRIES[..3],
        chosen: 9,
    };
    let frame = drawn(|canvas| beyond.draw(canvas));
    let (inside, outside) = ink(&frame, &ring(3));
    assert!(inside.iter().take(3).all(|pixels| *pixels < 4_000));
    assert!(inside.iter().take(3).all(|pixels| *pixels > 600));
    assert!(outside < 800, "{outside}");
    let none = RingMenu {
        entries: &[],
        chosen: 0,
    };
    assert!(
        drawn(|canvas| none.draw(canvas))
            .iter()
            .all(|pixel| *pixel == 0)
    );
}

/// The cells of a page with the band above them that holds its name.
fn page_targets(keys: usize, more: bool) -> Vec<Option<Target>> {
    let mut targets = page(keys, more).to_vec();
    targets.extend(list_targets().pop());
    targets
}

#[test]
fn the_key_grid_draws_each_key_and_the_page_change_inside_their_cells() {
    for count in 1..GRID_CELLS {
        for more in [false, true] {
            for chosen in 0..GRID_CELLS {
                let keys = KeyGrid {
                    title: "Edit",
                    keys: &ENTRIES[..count],
                    more,
                    chosen,
                };
                let frame = drawn(|canvas| keys.draw(canvas));
                let (inside, outside) = ink(&frame, &page_targets(count, more));
                let context = format!("{count} keys, more {more}, chosen {chosen}");
                assert_eq!(outside, 0, "{context}");
                for (index, pixels) in inside.iter().enumerate().take(GRID_CELLS) {
                    let shown = index < count || (more && index == GRID_CELLS - 1);
                    assert_eq!(
                        *pixels > 1_000,
                        shown,
                        "{context}: cell {index} has {pixels}"
                    );
                    assert_eq!(
                        *pixels > 9_000,
                        shown && index == chosen,
                        "{context}: cell {index} has {pixels}"
                    );
                }
                assert!(inside[GRID_CELLS] > 300, "{context}: the name has no ink");
            }
        }
    }
}

#[test]
fn the_key_grid_shows_five_keys_at_most_and_names_its_page() {
    let frame_of = |title: &str, keys: &[Entry<'_>], more: bool| {
        let keys = KeyGrid {
            title,
            keys,
            more,
            chosen: 0,
        };
        drawn(|canvas| keys.draw(canvas))
    };
    assert!(frame_of("Edit", &ENTRIES[..6], false) == frame_of("Edit", &ENTRIES[..5], false));
    assert!(frame_of("Edit", &ENTRIES[..3], false) != frame_of("Keys", &ENTRIES[..3], false));
    let alone = frame_of("Edit", &ENTRIES[..3], false);
    let with_more = frame_of("Edit", &ENTRIES[..3], true);
    let last = page(3, true)[GRID_CELLS - 1];
    for (x, y, _) in every_pixel() {
        let point = Point { x, y };
        let in_the_last_cell = last.is_some_and(|cell| cell.contains(point));
        if !in_the_last_cell {
            assert_eq!(lit(&alone, point), lit(&with_more, point), "{x}, {y}");
        }
    }
    assert!(alone != with_more);
}

fn rows() -> Vec<Row<'static>> {
    [
        (Icon::LightMode, "Brightness", "60%"),
        (Icon::Timer, "Dim after", "30 s"),
        (Icon::Bedtime, "Screen off", "2 min"),
        (Icon::Vibration, "Vibration", "Medium"),
        (Icon::Keyboard, WIDEST_NAME, WIDEST_NAME),
    ]
    .map(|(icon, label, value)| Row {
        entry: Entry { icon, label },
        value,
    })
    .to_vec()
}

/// The rows of the list with the band above them that holds the title.
fn list_targets() -> Vec<Option<Target>> {
    let mut targets: Vec<Option<Target>> = LIST.iter().copied().map(Some).collect();
    targets.push(Some(Target::Box {
        left: 113,
        top: 28,
        width: 240,
        height: 40,
    }));
    targets
}

#[test]
fn the_list_draws_the_chosen_row_between_its_neighbors() {
    let rows = rows();
    for chosen in 0..rows.len() {
        let list = ListView {
            title: "Settings",
            rows: &rows,
            chosen,
        };
        let frame = drawn(|canvas| list.draw(canvas));
        let (inside, outside) = ink(&frame, &list_targets());
        assert_eq!(outside, 0, "chosen {chosen}");
        assert_eq!(
            inside[0] > 600,
            chosen > 0,
            "chosen {chosen}: {}",
            inside[0]
        );
        assert!(inside[1] > 20_000, "chosen {chosen}: {}", inside[1]);
        assert_eq!(
            inside[2] > 600,
            chosen + 1 < rows.len(),
            "chosen {chosen}: {}",
            inside[2]
        );
        assert!(inside[0] < 9_000 && inside[2] < 9_000);
        assert!(inside[3] > 300, "the title has {}", inside[3]);
    }
}

#[test]
fn the_list_draws_each_row_in_the_place_that_the_hit_test_reads() {
    let rows = rows();
    for count in 0..=rows.len() {
        for chosen in 0..count.max(1) {
            let view = ListView {
                title: "Settings",
                rows: &rows[..count],
                chosen,
            };
            let frame = drawn(|canvas| view.draw(canvas));
            let places = list(count, chosen);
            let mut targets = places.to_vec();
            targets.extend(list_targets().pop());
            let (inside, outside) = ink(&frame, &targets);
            assert_eq!(outside, 0, "{count} rows, chosen {chosen}");
            for (index, place) in places.iter().enumerate() {
                assert_eq!(
                    inside[index] > 600,
                    place.is_some(),
                    "{count} rows, chosen {chosen}, place {index}"
                );
            }
        }
    }
}

/// The frame of a list with the given title and rows of an icon, a label, and a value.
fn listed(title: &str, rows: &[(Icon, &str, &str)], chosen: usize) -> Vec<u8> {
    let rows: Vec<Row<'_>> = rows
        .iter()
        .map(|(icon, label, value)| Row {
            entry: Entry { icon: *icon, label },
            value,
        })
        .collect();
    let view = ListView {
        title,
        rows: &rows,
        chosen,
    };
    drawn(|canvas| view.draw(canvas))
}

fn settings(brightness: u8, haptics: Haptics, rotation: Rotation) -> Settings {
    Percent::new(brightness)
        .and_then(|brightness| {
            Settings::new(brightness, 30, 120, haptics, KeyboardLayout::Us, rotation)
        })
        .unwrap_or_else(|| unreachable!("the test settings are valid"))
}

#[test]
fn the_system_list_names_each_setting_with_its_present_value() {
    for (settings, values) in [
        (Settings::DEFAULT, ["60%", "Medium", "0 deg"]),
        (
            settings(30, Haptics::Strong, Rotation::Quarter),
            ["30%", "Strong", "90 deg"],
        ),
        (
            settings(1, Haptics::Off, Rotation::Half),
            ["1%", "Off", "180 deg"],
        ),
        (
            settings(100, Haptics::Light, Rotation::ThreeQuarter),
            ["100%", "Light", "270 deg"],
        ),
    ] {
        let rows = [
            (Icon::LightMode, "Brightness", values[0]),
            (Icon::Vibration, "Vibration", values[1]),
            (Icon::ScreenRotation, "Rotation", values[2]),
        ];
        let system_rows = Setting::ALL.map(SystemRow::Setting);
        for (index, chosen) in system_rows.into_iter().enumerate() {
            let list = SystemList {
                rows: &system_rows,
                chosen,
                settings,
            };
            assert!(
                drawn(|canvas| list.draw(canvas)) == listed("System", &rows, index),
                "{chosen:?} with {values:?}"
            );
        }
    }
}

#[test]
fn the_system_list_names_the_key_row_with_its_own_icon_and_no_value() {
    let system_rows = [
        SystemRow::Keys,
        SystemRow::Setting(Setting::Brightness),
        SystemRow::Setting(Setting::Haptics),
    ];
    let rows = [
        (Icon::Apps, "Keys", ""),
        (Icon::LightMode, "Brightness", "60%"),
        (Icon::Vibration, "Vibration", "Medium"),
    ];
    for (index, chosen) in system_rows.into_iter().enumerate() {
        let list = SystemList {
            rows: &system_rows,
            chosen,
            settings: Settings::DEFAULT,
        };
        assert!(
            drawn(|canvas| list.draw(canvas)) == listed("System", &rows, index),
            "{chosen:?}"
        );
    }
}

#[test]
fn the_values_of_a_setting_show_in_their_order_under_its_name() {
    let brightness = ["20%", "40%", "60%", "80%", "100%"];
    let strengths = ["Off", "Light", "Medium", "Strong"];
    let rotations = ["0 deg", "90 deg", "180 deg", "270 deg"];
    for (setting, icon, title, labels) in [
        (
            Setting::Brightness,
            Icon::LightMode,
            "Brightness",
            &brightness[..],
        ),
        (
            Setting::Haptics,
            Icon::Vibration,
            "Vibration",
            &strengths[..],
        ),
        (
            Setting::Rotation,
            Icon::ScreenRotation,
            "Rotation",
            &rotations[..],
        ),
    ] {
        let rows: Vec<(Icon, &str, &str)> = labels.iter().map(|label| (icon, *label, "")).collect();
        for (index, chosen) in (0..setting.choices()).enumerate() {
            let list = ValueList { setting, chosen };
            assert!(
                drawn(|canvas| list.draw(canvas)) == listed(title, &rows, index),
                "{setting:?} at {chosen}"
            );
        }
    }
}

#[test]
fn the_list_shows_the_value_of_the_chosen_row_alone() {
    let mut rows = rows();
    let frame_with = |rows: &[Row<'_>], chosen: usize| {
        let list = ListView {
            title: "Settings",
            rows,
            chosen,
        };
        drawn(|canvas| list.draw(canvas))
    };
    let before = frame_with(&rows, 1);
    rows[1].value = "45 s";
    let chosen_changed = frame_with(&rows, 1);
    assert!(before != chosen_changed);
    rows[0].value = "100%";
    rows[2].value = "never";
    assert!(frame_with(&rows, 1) == chosen_changed);
}

#[test]
fn the_chosen_row_shows_a_value_of_seven_characters_whole() {
    let with_value = |value: &str| {
        let rows = [Row {
            entry: entry(Icon::Usb, "USB"),
            value,
        }];
        let list = ListView {
            title: "Diagnostics",
            rows: &rows,
            chosen: 0,
        };
        drawn(|canvas| list.draw(canvas))
    };
    for value in ["Mounted", "Medium", "Joined"] {
        let cut = format!("{}...", &value[..value.len() - 2]);
        assert!(with_value(value) != with_value(&cut), "{value}");
    }
    let widest = with_value(WIDEST_NAME);
    let (inside, outside) = ink(&widest, &list_targets());
    assert_eq!(outside, 0);
    assert!(inside[1] > 20_000);
}

#[test]
fn a_list_keeps_a_valid_choice_and_shows_nothing_without_rows() {
    let rows = rows();
    let last = ListView {
        title: "Settings",
        rows: &rows,
        chosen: rows.len() - 1,
    };
    let beyond = ListView {
        title: "Settings",
        rows: &rows,
        chosen: rows.len() + 7,
    };
    assert!(drawn(|canvas| beyond.draw(canvas)) == drawn(|canvas| last.draw(canvas)));
    let empty = ListView {
        title: "Settings",
        rows: &[],
        chosen: 0,
    };
    let frame = drawn(|canvas| empty.draw(canvas));
    let (inside, outside) = ink(&frame, &list_targets());
    assert_eq!((inside[0], inside[1], inside[2], outside), (0, 0, 0, 0));
    assert!(inside[3] > 300);
}

fn layer(level: Option<Level>, index: u8, count: u8) -> Vec<u8> {
    let view = LayerView {
        layer: ENTRIES[0],
        index,
        count,
        level,
    };
    drawn(|canvas| view.draw(canvas))
}

/// The lit pixels of a frame in the band along the edge of the panel.
fn rim(frame: &[u8]) -> u32 {
    let mut lit_pixels = 0;
    for (x, y, inside) in every_pixel() {
        let away = (f64::from(x) - 232.5).hypot(f64::from(y) - 232.5);
        if inside && away > 205.0 && lit(frame, Point { x, y }) > 127 {
            lit_pixels += 1;
        }
    }
    lit_pixels
}

#[test]
fn the_layer_view_shows_a_level_as_an_arc_along_the_rim() {
    let none = rim(&layer(None, 0, 3));
    let empty = rim(&layer(Some(Level::percent(0)), 0, 3));
    let half = rim(&layer(Some(Level::percent(50)), 0, 3));
    let full = rim(&layer(Some(Level::FULL), 0, 3));
    assert_eq!(none, 0);
    assert!(empty > 1_000, "{empty}");
    assert!(half > empty + 5_000, "{half}");
    assert!(full > half + 5_000, "{full}");
    let middle = (half - empty) as f64 / (full - empty) as f64;
    assert!((0.47..0.53).contains(&middle), "{middle:.3}");
}

#[test]
fn the_layer_view_states_a_level_in_digits_under_the_name() {
    let digits = |level: Option<Level>| -> Vec<u8> {
        let frame = layer(level, 0, 3);
        every_pixel()
            .filter(|(x, y, _)| (314..=358).contains(y) && (133..333).contains(x))
            .map(|(x, y, _)| lit(&frame, Point { x, y }))
            .collect()
    };
    let none = digits(None);
    assert!(none.iter().all(|pixel| *pixel == 0));
    let sixty = digits(Some(Level::percent(60)));
    assert!(sixty.iter().filter(|pixel| **pixel > 128).count() > 400);
    assert_ne!(sixty, digits(Some(Level::percent(61))));
    assert_ne!(digits(Some(Level::percent(0))), digits(Some(Level::FULL)));
    assert_ne!(
        digits(Some(Level::percent(1))),
        digits(Some(Level::percent(10)))
    );
    let widest = digits(Some(Level::FULL));
    assert!(
        widest.iter().filter(|pixel| **pixel > 128).count()
            > sixty.iter().filter(|pixel| **pixel > 128).count()
    );
}

#[test]
fn the_layer_view_marks_the_place_of_the_layer_among_the_layers() {
    let dots = |index: u8, count: u8| -> Vec<u8> {
        let frame = layer(None, index, count);
        every_pixel()
            .filter(|(_, y, _)| (372..=396).contains(y))
            .map(|(x, y, _)| lit(&frame, Point { x, y }))
            .collect()
    };
    let lit_in = |band: &[u8]| band.iter().filter(|pixel| **pixel > 127).count();
    assert_eq!(lit_in(&dots(0, 1)), 0);
    assert_eq!(lit_in(&dots(0, 0)), 0);
    let three = lit_in(&dots(1, 3));
    let eight = lit_in(&dots(1, 8));
    assert!(three > 150, "{three}");
    assert!(eight > three + 150, "{eight}");
    assert_ne!(dots(0, 3), dots(1, 3));
    assert_ne!(dots(1, 3), dots(2, 3));
    assert_eq!(lit_in(&dots(0, 3)), lit_in(&dots(2, 3)));
    assert_eq!(dots(7, 3), dots(2, 3));
}

#[test]
fn the_layer_view_names_the_layer_under_its_icon() {
    let named = |entry: Entry<'_>| {
        let view = LayerView {
            layer: entry,
            index: 0,
            count: 3,
            level: None,
        };
        drawn(|canvas| view.draw(canvas))
    };
    let volume = named(ENTRIES[0]);
    assert!(volume != named(entry(Icon::VolumeUp, "Media")));
    assert!(volume != named(entry(Icon::PlayPause, "Volume")));
    let widest = named(entry(Icon::Undo, WIDEST_NAME));
    for (x, y, inside) in every_pixel() {
        assert!(at_frame(&widest, x, y) == 0 || inside, "{x}, {y}");
    }
    let icon_rows = every_pixel()
        .filter(|(x, y, _)| (120..=220).contains(y) && lit(&volume, Point { x: *x, y: *y }) > 127)
        .count();
    let name_rows = every_pixel()
        .filter(|(x, y, _)| (250..=320).contains(y) && lit(&volume, Point { x: *x, y: *y }) > 127)
        .count();
    assert!(icon_rows > 2_000, "{icon_rows}");
    assert!(name_rows > 1_500, "{name_rows}");
}

fn at_frame(frame: &[u8], x: u16, y: u16) -> u8 {
    lit(frame, Point { x, y })
}

#[test]
fn every_screen_stays_on_the_round_panel() {
    let rows = rows();
    let frames = [
        layer(Some(Level::FULL), 2, 8),
        drawn(|canvas| {
            RingMenu {
                entries: &ENTRIES,
                chosen: 5,
            }
            .draw(canvas);
        }),
        drawn(|canvas| {
            KeyGrid {
                title: WIDEST_NAME,
                keys: &ENTRIES[..5],
                more: true,
                chosen: 5,
            }
            .draw(canvas);
        }),
        drawn(|canvas| {
            ListView {
                title: WIDEST_NAME,
                rows: &rows,
                chosen: 4,
            }
            .draw(canvas);
        }),
    ];
    for (index, frame) in frames.iter().enumerate() {
        let mut frame_copy = Frame::new();
        let canvas = frame_copy.canvas();
        assert_eq!(frame.len(), canvas.pixels().len());
        for (x, y, inside) in every_pixel() {
            assert!(
                at_frame(frame, x, y) == 0 || inside,
                "screen {index}: {x}, {y}"
            );
        }
        assert!(frame.contains(&255), "screen {index}");
        let _ = at(&canvas, 0, 0);
    }
}

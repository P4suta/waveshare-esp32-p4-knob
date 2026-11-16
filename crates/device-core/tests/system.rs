use device_core::{
    binding::{Action, Layer, Name, Page, Profile, SoftKey},
    icon::Icon,
    registry::DESK,
    settings::Setting,
    system::{SystemRow, SystemRows},
};

const HAPTICS: SystemRow = SystemRow::Setting(Setting::Haptics);

/// A profile of one layer without a page of soft keys.
fn plain() -> Option<Profile> {
    Profile::new(name("Plain"), &[Layer::new(name("Layer"))], &[], 0).ok()
}

#[test]
fn the_system_list_holds_the_display_row_the_vibration_and_the_tools_in_that_order() {
    let plain = plain();
    assert!(plain.is_some());
    let Some(plain) = plain else { return };
    let rows = SystemRows::of(&plain);
    assert_eq!(
        rows.as_slice(),
        [
            SystemRow::Display,
            HAPTICS,
            SystemRow::Battery,
            SystemRow::Tools
        ]
    );
    assert!(rows.as_slice().len() <= SystemRows::MOST);
    assert_eq!(SystemRows::MOST, 5, "a list holds five rows or fewer");
}

#[test]
fn the_system_list_of_the_built_in_profile_starts_with_the_key_row() {
    assert_eq!(
        SystemRows::of(&DESK).as_slice(),
        [
            SystemRow::Keys,
            SystemRow::Display,
            HAPTICS,
            SystemRow::Battery,
            SystemRow::Tools
        ]
    );
}

fn name(text: &str) -> Name {
    Name::new(text).unwrap_or_else(|| unreachable!("test names are valid"))
}

/// A profile of one layer with one page of one soft key.
fn paged() -> Option<Profile> {
    let key = SoftKey::new(name("Key"), Icon::Keyboard, Action::None);
    let page = Page::new(name("Page"), &[key])?;
    Profile::new(name("Paged"), &[Layer::new(name("Layer"))], &[], 0)
        .ok()?
        .with_pages(&[page])
        .ok()
}

#[test]
fn the_system_list_of_a_profile_with_pages_starts_with_the_key_row() {
    let paged = paged();
    assert!(paged.is_some());
    let Some(paged) = paged else { return };
    let rows = SystemRows::of(&paged);
    assert_eq!(
        rows.as_slice(),
        [
            SystemRow::Keys,
            SystemRow::Display,
            HAPTICS,
            SystemRow::Battery,
            SystemRow::Tools
        ]
    );
    assert_eq!(rows.as_slice().len(), SystemRows::MOST);
    assert_eq!(rows.position(SystemRow::Keys), Some(0));
    assert_eq!(rows.beside(SystemRow::Keys, true), Some(SystemRow::Display));
    assert_eq!(
        rows.beside(SystemRow::Display, false),
        Some(SystemRow::Keys)
    );
    assert_eq!(rows.beside(SystemRow::Keys, false), None);

    let plain = plain();
    assert!(plain.is_some());
    let Some(plain) = plain else { return };
    let rows = SystemRows::of(&plain);
    assert_eq!(
        rows.as_slice(),
        [
            SystemRow::Display,
            HAPTICS,
            SystemRow::Battery,
            SystemRow::Tools
        ]
    );
    assert_eq!(rows.position(SystemRow::Keys), None);
    assert_eq!(rows.beside(SystemRow::Keys, true), None);
}

#[test]
fn a_row_names_its_place_and_its_neighbors_up_to_both_ends() {
    let plain = plain();
    assert!(plain.is_some());
    let Some(plain) = plain else { return };
    let rows = SystemRows::of(&plain);
    assert_eq!(
        [
            SystemRow::Display,
            HAPTICS,
            SystemRow::Battery,
            SystemRow::Tools
        ]
        .map(|row| rows.position(row)),
        [Some(0), Some(1), Some(2), Some(3)]
    );
    assert_eq!(rows.beside(SystemRow::Display, true), Some(HAPTICS));
    assert_eq!(rows.beside(HAPTICS, true), Some(SystemRow::Battery));
    assert_eq!(
        rows.beside(SystemRow::Battery, true),
        Some(SystemRow::Tools)
    );
    assert_eq!(rows.beside(SystemRow::Tools, true), None);
    assert_eq!(
        rows.beside(SystemRow::Tools, false),
        Some(SystemRow::Battery)
    );
    assert_eq!(rows.beside(SystemRow::Battery, false), Some(HAPTICS));
    assert_eq!(rows.beside(HAPTICS, false), Some(SystemRow::Display));
    assert_eq!(rows.beside(SystemRow::Display, false), None);
    assert_eq!(
        rows.position(SystemRow::Setting(Setting::Brightness)),
        None,
        "the display list holds the brightness"
    );
}

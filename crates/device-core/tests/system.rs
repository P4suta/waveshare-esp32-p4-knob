use device_core::{
    binding::{Action, Layer, Name, Page, Profile, SoftKey},
    icon::Icon,
    registry::DESK,
    settings::Setting,
    system::{SystemRow, SystemRows},
};

const BRIGHTNESS: SystemRow = SystemRow::Setting(Setting::Brightness);
const HAPTICS: SystemRow = SystemRow::Setting(Setting::Haptics);
const ROTATION: SystemRow = SystemRow::Setting(Setting::Rotation);

/// A profile of one layer without a page of soft keys.
fn plain() -> Option<Profile> {
    Profile::new(name("Plain"), &[Layer::new(name("Layer"))], &[], 0).ok()
}

#[test]
fn the_system_list_holds_each_setting_in_the_order_of_the_settings() {
    let plain = plain();
    assert!(plain.is_some());
    let Some(plain) = plain else { return };
    let rows = SystemRows::of(&plain);
    assert_eq!(
        rows.as_slice(),
        [BRIGHTNESS, HAPTICS, ROTATION, SystemRow::Tools]
    );
    assert!(rows.as_slice().len() <= SystemRows::MOST);
}

#[test]
fn the_system_list_of_the_built_in_profile_starts_with_the_key_row() {
    assert_eq!(
        SystemRows::of(&DESK).as_slice(),
        [
            SystemRow::Keys,
            BRIGHTNESS,
            HAPTICS,
            ROTATION,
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
            BRIGHTNESS,
            HAPTICS,
            ROTATION,
            SystemRow::Tools
        ]
    );
    assert_eq!(rows.as_slice().len(), SystemRows::MOST);
    assert_eq!(rows.position(SystemRow::Keys), Some(0));
    assert_eq!(rows.beside(SystemRow::Keys, true), Some(BRIGHTNESS));
    assert_eq!(rows.beside(BRIGHTNESS, false), Some(SystemRow::Keys));
    assert_eq!(rows.beside(SystemRow::Keys, false), None);

    let plain = plain();
    assert!(plain.is_some());
    let Some(plain) = plain else { return };
    let rows = SystemRows::of(&plain);
    assert_eq!(
        rows.as_slice(),
        [BRIGHTNESS, HAPTICS, ROTATION, SystemRow::Tools]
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
        [BRIGHTNESS, HAPTICS, ROTATION].map(|row| rows.position(row)),
        [Some(0), Some(1), Some(2)]
    );
    assert_eq!(rows.beside(BRIGHTNESS, true), Some(HAPTICS));
    assert_eq!(rows.beside(HAPTICS, true), Some(ROTATION));
    assert_eq!(rows.beside(ROTATION, true), Some(SystemRow::Tools));
    assert_eq!(rows.beside(SystemRow::Tools, true), None);
    assert_eq!(rows.beside(ROTATION, false), Some(HAPTICS));
    assert_eq!(rows.beside(HAPTICS, false), Some(BRIGHTNESS));
    assert_eq!(rows.beside(BRIGHTNESS, false), None);
}

use device_core::{
    registry::DESK,
    settings::Setting,
    system::{SystemRow, SystemRows},
};

const BRIGHTNESS: SystemRow = SystemRow::Setting(Setting::Brightness);
const HAPTICS: SystemRow = SystemRow::Setting(Setting::Haptics);
const ROTATION: SystemRow = SystemRow::Setting(Setting::Rotation);

#[test]
fn the_system_list_holds_each_setting_in_the_order_of_the_settings() {
    let rows = SystemRows::of(&DESK);
    assert_eq!(rows.as_slice(), [BRIGHTNESS, HAPTICS, ROTATION]);
    assert!(rows.as_slice().len() <= SystemRows::MOST);
}

#[test]
fn a_row_names_its_place_and_its_neighbors_up_to_both_ends() {
    let rows = SystemRows::of(&DESK);
    assert_eq!(
        [BRIGHTNESS, HAPTICS, ROTATION].map(|row| rows.position(row)),
        [Some(0), Some(1), Some(2)]
    );
    assert_eq!(rows.beside(BRIGHTNESS, true), Some(HAPTICS));
    assert_eq!(rows.beside(HAPTICS, true), Some(ROTATION));
    assert_eq!(rows.beside(ROTATION, true), None);
    assert_eq!(rows.beside(ROTATION, false), Some(HAPTICS));
    assert_eq!(rows.beside(HAPTICS, false), Some(BRIGHTNESS));
    assert_eq!(rows.beside(BRIGHTNESS, false), None);
}

use device_core::{
    binding::{Action, Layer, Name, Page, Profile, SoftKey},
    icon::Icon,
    registry::DESK,
    settings::Setting,
    system::{DeviceRow, SettingsRow, SystemRow, SystemRows},
};

/// A profile of one layer without a page of soft keys.
fn plain() -> Option<Profile> {
    Profile::new(name("Plain"), &[Layer::new(name("Layer"))], &[], 0).ok()
}

#[test]
fn the_system_list_holds_the_settings_the_tools_and_the_device_in_that_order() {
    let plain = plain();
    assert!(plain.is_some());
    let Some(plain) = plain else { return };
    let rows = SystemRows::of(&plain);
    assert_eq!(
        rows.as_slice(),
        [SystemRow::Settings, SystemRow::Tools, SystemRow::Device]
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
            SystemRow::Settings,
            SystemRow::Tools,
            SystemRow::Device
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
    assert_eq!(rows.position(SystemRow::Keys), Some(0));
    assert_eq!(
        rows.beside(SystemRow::Keys, true),
        Some(SystemRow::Settings)
    );
    assert_eq!(
        rows.beside(SystemRow::Settings, false),
        Some(SystemRow::Keys)
    );
    assert_eq!(rows.beside(SystemRow::Keys, false), None);

    let plain = plain();
    assert!(plain.is_some());
    let Some(plain) = plain else { return };
    let rows = SystemRows::of(&plain);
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
        [SystemRow::Settings, SystemRow::Tools, SystemRow::Device].map(|row| rows.position(row)),
        [Some(0), Some(1), Some(2)]
    );
    assert_eq!(
        rows.beside(SystemRow::Settings, true),
        Some(SystemRow::Tools)
    );
    assert_eq!(rows.beside(SystemRow::Tools, true), Some(SystemRow::Device));
    assert_eq!(rows.beside(SystemRow::Device, true), None);
    assert_eq!(
        rows.beside(SystemRow::Device, false),
        Some(SystemRow::Tools)
    );
    assert_eq!(
        rows.beside(SystemRow::Tools, false),
        Some(SystemRow::Settings)
    );
    assert_eq!(rows.beside(SystemRow::Settings, false), None);
}

#[test]
fn the_settings_list_holds_the_display_group_and_each_setting_off_the_display_list() {
    assert_eq!(
        SettingsRow::ALL,
        [
            SettingsRow::Display,
            SettingsRow::Setting(Setting::Haptics),
            SettingsRow::Setting(Setting::Sound)
        ]
    );
    for setting in Setting::ALL {
        assert_eq!(
            SettingsRow::ALL.contains(&SettingsRow::Setting(setting)),
            !setting.on_display(),
            "{setting:?}"
        );
    }
    assert!(SettingsRow::ALL.len() <= SystemRows::MOST);
}

#[test]
fn the_device_list_holds_the_battery_and_the_diagnostics() {
    assert_eq!(DeviceRow::ALL, [DeviceRow::Battery, DeviceRow::Diagnostics]);
    assert!(DeviceRow::ALL.len() <= SystemRows::MOST);
}

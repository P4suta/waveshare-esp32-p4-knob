use device_core::{
    binding::{Action, Layer, Name, Page, Profile, SoftKey},
    diagnostics::Sheet,
    icon::Icon,
    registry::DESK,
    settings::{Home, Setting},
    system::{BluetoothRow, DeviceRow, SettingsRow, SystemRow, SystemRows, WirelessRow},
    tools::Tool,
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
    let rows = SystemRows::of(&plain, false);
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
        SystemRows::of(&DESK, false).as_slice(),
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
    let rows = SystemRows::of(&paged, false);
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
    let rows = SystemRows::of(&plain, false);
    assert_eq!(rows.position(SystemRow::Keys), None);
    assert_eq!(rows.beside(SystemRow::Keys, true), None);
}

#[test]
fn a_board_with_a_radio_ends_the_system_list_with_the_wireless_row() {
    let plain = plain();
    let paged = paged();
    assert!(plain.is_some() && paged.is_some());
    let (Some(plain), Some(paged)) = (plain, paged) else {
        return;
    };
    assert_eq!(
        SystemRows::of(&plain, true).as_slice(),
        [
            SystemRow::Settings,
            SystemRow::Tools,
            SystemRow::Device,
            SystemRow::Wireless
        ]
    );
    assert_eq!(
        SystemRows::of(&paged, true).as_slice(),
        [
            SystemRow::Keys,
            SystemRow::Settings,
            SystemRow::Tools,
            SystemRow::Device,
            SystemRow::Wireless
        ],
        "the key row and the wireless row fill all five places"
    );
    assert_eq!(
        SystemRows::of(&paged, false).position(SystemRow::Wireless),
        None,
        "a board without a radio offers no wireless row"
    );
}

#[test]
fn the_wireless_list_holds_the_bluetooth_and_wifi_rows_and_the_bluetooth_list_holds_its_settings() {
    assert_eq!(
        WirelessRow::ALL.as_slice(),
        [WirelessRow::Bluetooth, WirelessRow::Wifi].as_slice()
    );
    assert_eq!(
        BluetoothRow::ALL.as_slice(),
        [
            BluetoothRow::Setting(Setting::RadioHost),
            BluetoothRow::Pair
        ]
        .as_slice()
    );
    assert!(
        Setting::BLUETOOTH
            .iter()
            .all(|setting| BluetoothRow::ALL.contains(&BluetoothRow::Setting(*setting)))
    );
    assert!(WirelessRow::ALL.len() <= SystemRows::MOST);
    assert!(BluetoothRow::ALL.len() <= SystemRows::MOST);
}

#[test]
fn a_row_names_its_place_and_its_neighbors_up_to_both_ends() {
    let plain = plain();
    assert!(plain.is_some());
    let Some(plain) = plain else { return };
    let rows = SystemRows::of(&plain, false);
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
fn the_settings_list_holds_the_display_group_and_each_setting_whose_home_it_is() {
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
            setting.home() == Home::Settings,
            "{setting:?}"
        );
    }
    assert!(SettingsRow::ALL.len() <= SystemRows::MOST);
}

#[test]
fn the_device_list_holds_the_battery_the_diagnostics_and_the_audio_microphones_and_program_pages() {
    assert_eq!(
        DeviceRow::ALL.as_slice(),
        [
            DeviceRow::Battery,
            DeviceRow::Diagnostics,
            DeviceRow::Audio,
            DeviceRow::Microphones,
            DeviceRow::Program
        ]
        .as_slice()
    );
    assert!(DeviceRow::ALL.len() <= SystemRows::MOST);
}

#[test]
fn the_diagnostics_list_holds_five_pages_or_fewer_and_every_other_page_has_a_row_elsewhere() {
    assert!(
        Sheet::LISTED.len() <= SystemRows::MOST,
        "the diagnostics list holds {} pages",
        Sheet::LISTED.len()
    );
    let unlisted: Vec<Sheet> = Sheet::ALL
        .into_iter()
        .filter(|page| !Sheet::LISTED.contains(page))
        .collect();
    assert_eq!(
        unlisted,
        [
            Sheet::Audio,
            Sheet::Microphones,
            Sheet::Program,
            Sheet::Wifi
        ],
        "the device list opens the first three pages and the wireless list the last one"
    );
    assert!(Sheet::LISTED.iter().all(|page| Sheet::ALL.contains(page)));
}

#[test]
fn the_tools_list_holds_five_rows_or_fewer() {
    assert!(
        Tool::ALL.len() <= SystemRows::MOST,
        "the tools list holds {} rows",
        Tool::ALL.len()
    );
}

#[test]
fn the_display_list_holds_five_rows_or_fewer() {
    assert!(
        Setting::DISPLAY.len() <= SystemRows::MOST,
        "the display list holds {} rows",
        Setting::DISPLAY.len()
    );
}

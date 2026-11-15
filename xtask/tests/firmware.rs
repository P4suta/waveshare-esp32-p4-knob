use xtask::firmware::{
    ComponentInputs, RadioComponent, RegistryComponent, Selection, Variant, components_manifest,
    forbidden_symbol, manifest_file_name, missing_symbols, unmet_setting,
};

const INPUTS: ComponentInputs<'static> = ComponentInputs {
    vendored_radio: "/repo/vendor/esp-extconn",
    local: "/repo/firmware/components/knob_usb",
    bindings: "/repo/firmware/components/bindings.h",
};

#[test]
fn the_components_manifest_names_absolute_inputs() -> Result<(), toml::de::Error> {
    let vendored =
        components_manifest(RadioComponent::Vendored, &[], &INPUTS).parse::<toml::Table>()?;
    let radio = &vendored["extra_components"][0];
    assert_eq!(
        radio["component_dirs"][0].as_str(),
        Some("/repo/vendor/esp-extconn")
    );
    assert!(radio.get("remote_component").is_none());
    assert!(radio.get("bindings_header").is_none());

    let registry = components_manifest(RadioComponent::Registry { version: "0.4.0" }, &[], &INPUTS)
        .parse::<toml::Table>()?;
    let radio = &registry["extra_components"][0];
    assert_eq!(
        radio["remote_component"]["name"].as_str(),
        Some("espressif/esp-extconn")
    );
    assert_eq!(radio["remote_component"]["version"].as_str(), Some("0.4.0"));
    assert!(radio.get("component_dirs").is_none());

    for manifest in [&vendored, &registry] {
        let components = manifest["extra_components"].as_array();
        assert_eq!(components.map(Vec::len), Some(2));
        let local = &manifest["extra_components"][1];
        assert_eq!(
            local["component_dirs"][0].as_str(),
            Some("/repo/firmware/components/knob_usb")
        );
        assert_eq!(
            local["bindings_header"].as_str(),
            Some("/repo/firmware/components/bindings.h")
        );
    }
    Ok(())
}

#[test]
fn the_manifest_name_changes_with_any_component_input() {
    let source: (&str, &[u8]) = ("knob_usb/knob_usb.c", b"start");
    let header: (&str, &[u8]) = ("bindings.h", b"include");
    let name = manifest_file_name(&[source, header]);
    assert!(name.starts_with("components-"));
    assert!(name.ends_with(".toml"));
    assert_eq!(manifest_file_name(&[source, header]), name);
    assert_eq!(manifest_file_name(&[header, source]), name);

    assert_ne!(
        manifest_file_name(&[("knob_usb/knob_usb.c", b"stop".as_slice()), header]),
        name
    );
    assert_ne!(
        manifest_file_name(&[("knob_usb/renamed.c", b"start".as_slice()), header]),
        name
    );
    assert_ne!(manifest_file_name(&[source]), name);
    assert_ne!(
        manifest_file_name(&[("ab", b"c".as_slice())]),
        manifest_file_name(&[("a", b"bc".as_slice())])
    );
    assert_ne!(
        manifest_file_name(&[("a", b"b".as_slice()), ("c", b"".as_slice())]),
        manifest_file_name(&[("a", b"".as_slice()), ("c", b"b".as_slice())])
    );
}

#[test]
fn every_variant_round_trips_through_its_name() {
    for variant in Variant::ALL {
        assert_eq!(Variant::parse(variant.name()), Some(variant));
    }
    assert_eq!(Variant::parse("radio"), None);
    assert_eq!(Variant::parse(""), None);
}

#[test]
fn a_selection_names_one_variant_or_all_of_them() {
    assert_eq!(Selection::parse("all"), Some(Selection::All));
    assert_eq!(
        Selection::parse("idf61"),
        Some(Selection::One(Variant::Idf61))
    );
    assert_eq!(Selection::parse("everything"), None);
    assert_eq!(Selection::All.variants(), Variant::ALL);
    assert_eq!(
        Selection::One(Variant::RadioB).variants(),
        [Variant::RadioB]
    );
}

#[test]
fn the_emulator_variant_stays_out_of_device_selections() {
    assert!(!Variant::ALL.contains(&Variant::Emulator));
    assert_eq!(Variant::parse("emulator"), None);
    assert_eq!(Selection::parse("emulator"), None);
    assert_eq!(Variant::Emulator.name(), "emulator");
    assert_eq!(Variant::Emulator.framework(), Variant::RadioA.framework());
    assert_eq!(Variant::Emulator.radio(), Variant::RadioA.radio());
    assert_eq!(Variant::Emulator.registry_components(), []);

    let device = Variant::RadioA.sdkconfig_defaults();
    let emulator = Variant::Emulator.sdkconfig_defaults();
    assert!(emulator.starts_with(device));
    assert_eq!(
        emulator.get(device.len()..),
        Some(["sdkconfig.defaults.emulator"].as_slice())
    );
}

#[test]
fn variants_differ_in_framework_release_and_radio_component() {
    assert_eq!(Variant::RadioA.framework(), "v5.5.6");
    assert_eq!(Variant::RadioB.framework(), "v5.5.6");
    assert_eq!(Variant::Idf61.framework(), "v6.1");
    assert_eq!(Variant::RadioA.radio(), RadioComponent::Vendored);
    assert_eq!(Variant::Idf61.radio(), RadioComponent::Vendored);
    assert_eq!(
        Variant::RadioB.radio(),
        RadioComponent::Registry { version: "0.4.0" }
    );
    assert!(
        Variant::Idf61
            .sdkconfig_defaults()
            .starts_with(Variant::RadioA.sdkconfig_defaults())
    );
    assert_ne!(
        Variant::Idf61.sdkconfig_defaults(),
        Variant::RadioA.sdkconfig_defaults()
    );
}

#[test]
fn a_required_setting_must_be_present_with_its_value() {
    let sdkconfig =
        "# comment\nCONFIG_A=y\nCONFIG_PIN=18\nCONFIG_NAME=\"esp32\"\n# CONFIG_OFF is not set\n";
    let required = [
        ("CONFIG_A", "y"),
        ("CONFIG_PIN", "18"),
        ("CONFIG_NAME", "\"esp32\""),
    ];
    assert_eq!(unmet_setting(sdkconfig, &required), None);
    assert_eq!(
        unmet_setting(sdkconfig, &[("CONFIG_A", "y"), ("CONFIG_PIN", "19")]),
        Some(("CONFIG_PIN", "19"))
    );
    assert_eq!(
        unmet_setting(sdkconfig, &[("CONFIG_OFF", "y")]),
        Some(("CONFIG_OFF", "y"))
    );
    assert_eq!(
        unmet_setting(sdkconfig, &[("CONFIG_MISSING", "y")]),
        Some(("CONFIG_MISSING", "y"))
    );
    assert_eq!(
        unmet_setting("CONFIG_PIN=180\n", &[("CONFIG_PIN", "18")]),
        Some(("CONFIG_PIN", "18"))
    );
    assert_eq!(
        unmet_setting("CONFIG_PIN_EXTRA=18\n", &[("CONFIG_PIN", "18")]),
        Some(("CONFIG_PIN", "18"))
    );
}

#[test]
fn a_forbidden_symbol_is_reported_by_name() {
    let forbidden = ["esp_bt_controller_init", "i2c_acquire_bus_handle"];
    assert_eq!(
        forbidden_symbol(["app_main", "esp_wifi_init"], &forbidden),
        None
    );
    assert_eq!(
        forbidden_symbol(["app_main", "i2c_acquire_bus_handle"], &forbidden),
        Some("i2c_acquire_bus_handle")
    );
    assert_eq!(
        forbidden_symbol(["esp_bt_controller_init_extra"], &forbidden),
        None
    );
}

#[test]
fn every_missing_required_symbol_is_reported_in_order() {
    let required = ["esp_extconn_init", "knob_usb_start", "esp_wifi_init"];
    assert_eq!(
        missing_symbols(
            &[
                "main",
                "esp_wifi_init",
                "knob_usb_start",
                "esp_extconn_init"
            ],
            &required
        ),
        Vec::<&str>::new()
    );
    assert_eq!(
        missing_symbols(&["esp_extconn_init"], &required),
        ["knob_usb_start", "esp_wifi_init"]
    );
    assert_eq!(
        missing_symbols(
            &["knob_usb_start_extra", "esp_extconn_init", "esp_wifi_init"],
            &required
        ),
        ["knob_usb_start"]
    );
    assert_eq!(missing_symbols(&[], &required), required);
}

#[test]
fn the_newer_framework_takes_the_message_client_from_the_registry() -> Result<(), toml::de::Error> {
    let client = RegistryComponent {
        name: "espressif/mqtt",
        version: "1.1.0",
    };
    assert_eq!(Variant::RadioA.registry_components(), []);
    assert_eq!(Variant::RadioB.registry_components(), []);
    assert_eq!(Variant::Idf61.registry_components(), [client]);

    let manifest =
        components_manifest(RadioComponent::Vendored, &[client], &INPUTS).parse::<toml::Table>()?;
    assert_eq!(
        manifest["extra_components"].as_array().map(Vec::len),
        Some(3)
    );
    let remote = &manifest["extra_components"][1];
    assert_eq!(
        remote["remote_component"]["name"].as_str(),
        Some("espressif/mqtt")
    );
    assert_eq!(
        remote["remote_component"]["version"].as_str(),
        Some("1.1.0")
    );
    assert!(remote.get("component_dirs").is_none());
    assert!(remote.get("bindings_header").is_none());
    assert_eq!(
        manifest["extra_components"][2]["bindings_header"].as_str(),
        Some("/repo/firmware/components/bindings.h")
    );
    Ok(())
}

use knobctl::{
    client::Welcome,
    daemon::{ConfigFault, Daemon, Deed, Look, config, front_app, front_asn, volume_settings},
};

fn welcome(active: u8, filled: [bool; 4]) -> Welcome {
    Welcome {
        active,
        filled,
        firmware: "knob".to_owned(),
    }
}

#[test]
fn an_app_whose_slot_the_device_holds_empty_or_refuses_takes_the_default_slot() {
    let mut empty = daemon();
    empty.connected(&welcome(2, [true, false, true, false]));
    assert_eq!(
        empty.look(&look(Some("com.apple.Safari"), None)),
        [Deed::Select(0)],
        "an empty slot"
    );
    let mut refusing = daemon();
    refusing.connected(&welcome(0, [true, true, true, false]));
    assert_eq!(
        refusing.look(&look(Some("com.apple.Safari"), None)),
        [Deed::Select(1)]
    );
    refusing.refused(1);
    assert_eq!(
        refusing.look(&look(Some("com.apple.Safari"), None)),
        [Deed::Select(0)],
        "a refused slot"
    );
}

#[test]
fn a_reconnected_daemon_selects_nothing_that_the_welcome_names_as_active() {
    let mut reconnected = daemon();
    reconnected.connected(&welcome(1, [true, true, true, false]));
    assert_eq!(reconnected.look(&look(Some("com.apple.Safari"), None)), []);
}

const CONFIG: &str = r#"
default_slot = 0

[apps]
"com.apple.Safari" = 1
"com.microsoft.VSCode" = 2

[actions]
7 = ["shortcuts", "run", "Focus on"]
"#;

fn look(app: Option<&str>, volume: Option<(u8, bool)>) -> Look {
    Look {
        app: app.map(str::to_owned),
        volume,
    }
}

fn daemon() -> Daemon {
    Daemon::new(config(CONFIG).unwrap_or_default())
}

#[test]
fn the_daemon_selects_once_for_each_change_of_the_frontmost_app() {
    let mut daemon = daemon();
    assert_eq!(
        daemon.look(&look(Some("com.apple.Safari"), None)),
        [Deed::Select(1)]
    );
    assert_eq!(daemon.look(&look(Some("com.apple.Safari"), None)), []);
    assert_eq!(
        daemon.look(&look(Some("com.microsoft.VSCode"), None)),
        [Deed::Select(2)]
    );
    assert_eq!(
        daemon.look(&look(Some("com.apple.Terminal"), None)),
        [Deed::Select(0)],
        "an app without a slot takes the default slot"
    );
    assert_eq!(daemon.look(&look(Some("com.apple.Finder"), None)), []);
    assert_eq!(
        daemon.look(&look(Some("com.apple.Safari"), None)),
        [Deed::Select(1)]
    );
    assert_eq!(
        daemon.look(&look(None, None)),
        [Deed::Select(0)],
        "an unknown frontmost app takes the default slot"
    );
}

#[test]
fn the_daemon_sends_each_change_of_the_volume_once_and_again_after_a_restart() {
    let mut daemon = daemon();
    assert_eq!(
        daemon.look(&look(None, Some((40, false)))),
        [
            Deed::Select(0),
            Deed::Volume {
                percent: 40,
                muted: false
            }
        ]
    );
    assert_eq!(daemon.look(&look(None, Some((40, false)))), []);
    assert_eq!(
        daemon.look(&look(None, Some((40, true)))),
        [Deed::Volume {
            percent: 40,
            muted: true
        }]
    );
    assert_eq!(
        daemon.look(&look(None, None)),
        [],
        "an unknown volume sends nothing"
    );
    daemon.forget();
    assert_eq!(
        daemon.look(&look(None, Some((40, true)))),
        [
            Deed::Select(0),
            Deed::Volume {
                percent: 40,
                muted: true
            }
        ],
        "a device that started again knows neither the slot nor the volume"
    );
}

#[test]
fn a_host_action_runs_the_command_of_its_number_alone() {
    let daemon = daemon();
    assert_eq!(
        daemon.action(7),
        Some(Deed::Run(Vec::from([
            "shortcuts".to_owned(),
            "run".to_owned(),
            "Focus on".to_owned()
        ])))
    );
    assert_eq!(daemon.action(8), None);
}

#[test]
fn a_configuration_with_a_slot_outside_the_device_or_a_faulty_command_is_refused() {
    assert_eq!(
        config("[apps]\n\"com.apple.Safari\" = 4\n"),
        Err(ConfigFault::Slot(4))
    );
    assert_eq!(config("default_slot = 9\n"), Err(ConfigFault::Slot(9)));
    assert_eq!(
        config("[actions]\n7 = []\n"),
        Err(ConfigFault::Command("7".to_owned()))
    );
    assert_eq!(
        config("[actions]\nfocus = [\"open\"]\n"),
        Err(ConfigFault::Action("focus".to_owned()))
    );
    assert!(matches!(config("slots = 3\n"), Err(ConfigFault::Syntax(_))));
}

#[test]
fn the_readers_take_the_outputs_of_the_macos_tools() {
    assert_eq!(front_asn("ASN:0x0-0x1d01d:\n"), Some("ASN:0x0-0x1d01d:"));
    assert_eq!(front_asn("\n"), None);
    // The output that `lsappinfo info -only bundleid` printed on macOS 27.2 on 2026-11-16.
    assert_eq!(
        front_app("[ NULL ]  ASN:0x0-0x3b10b0d: (in front) \n    bundleID=\"com.apple.Safari\"\n"),
        Some("com.apple.Safari".to_owned())
    );
    assert_eq!(
        front_app("[ NULL ]  ASN:0x0-0x3b10b0d: (in front) \n"),
        None
    );
    assert_eq!(front_app("    bundleID=[ NULL ]\n"), None);
    assert_eq!(
        volume_settings(
            "output volume:44, input volume:50, alert volume:100, output muted:false\n"
        ),
        Some((44, false))
    );
    assert_eq!(
        volume_settings("output volume:100, input volume:50, alert volume:100, output muted:true"),
        Some((100, true))
    );
    assert_eq!(
        volume_settings(
            "output volume:missing value, input volume:missing value, alert volume:100, output muted:missing value"
        ),
        None
    );
}

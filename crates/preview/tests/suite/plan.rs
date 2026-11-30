use device_core::registry::DESK;
use device_preview::{
    image::png,
    plan::{Export, ExportFault, HELP, OPTIONS, Plan, PlanFault},
    replay::{NoFrame, Recording, replay},
    script::parse,
};
use std::{
    ffi::OsString,
    io,
    num::NonZeroU32,
    path::{Path, PathBuf},
};

fn record(script: &str) -> io::Result<Recording> {
    replay(&DESK, &parse(script).map_err(io::Error::other)?)
}

fn export(png: Option<&str>, raw: Option<&str>, log: Option<&str>) -> Export {
    Export {
        script: PathBuf::from("steps.events"),
        png: png.map(PathBuf::from),
        raw: raw.map(PathBuf::from),
        log: log.map(PathBuf::from),
    }
}

#[test]
fn an_export_states_each_file_with_its_bytes() -> io::Result<()> {
    let recording = record("link up\nwait 600\n")?;
    let frame = recording.frame().map_err(io::Error::other)?;
    let export = export(Some("frame.png"), Some("frame.raw"), Some("outputs.log"));
    let files = export.files(&recording).map_err(io::Error::other)?;
    let image = png(frame).map_err(io::Error::other)?;
    let log = recording.log().into_bytes();
    let expected: [(&Path, &[u8]); 3] = [
        (Path::new("frame.png"), &image),
        (Path::new("frame.raw"), frame),
        (Path::new("outputs.log"), &log),
    ];
    assert_eq!(files.len(), expected.len());
    for ((path, bytes), (expected_path, expected_bytes)) in files.iter().zip(expected) {
        assert_eq!(*path, expected_path);
        assert!(bytes == expected_bytes, "{} differs", path.display());
    }
    Ok(())
}

#[test]
fn an_export_that_needs_a_frame_states_no_file_without_one() -> io::Result<()> {
    let recording = record("link up\nwait 100\n")?;
    for export in [
        export(Some("frame.png"), None, Some("outputs.log")),
        export(None, Some("frame.raw"), Some("outputs.log")),
    ] {
        assert_eq!(
            export.files(&recording),
            Err(ExportFault::Frame(NoFrame)),
            "{export:?}"
        );
    }
    let log = export(None, None, Some("outputs.log"));
    let files = log.files(&recording).map_err(io::Error::other)?;
    assert_eq!(files.len(), 1);
    assert!(
        files
            .first()
            .is_some_and(|(path, bytes)| *path == Path::new("outputs.log")
                && *bytes == recording.log().into_bytes())
    );
    Ok(())
}

fn plan(arguments: &[&str]) -> Result<Plan, PlanFault> {
    Plan::parse(arguments.iter().map(OsString::from))
}

fn path(text: &str) -> Option<PathBuf> {
    Some(PathBuf::from(text))
}

#[test]
fn no_argument_opens_the_window() {
    assert_eq!(
        plan(&[]),
        Ok(Plan::Window {
            script: None,
            frames: None,
            serial: None,
            card: None
        })
    );
}

#[test]
fn a_script_without_a_file_to_write_plays_in_the_window() {
    assert_eq!(
        plan(&["--replay", "desk steps.events"]),
        Ok(Plan::Window {
            script: path("desk steps.events"),
            frames: None,
            serial: None,
            card: None
        })
    );
    assert_eq!(
        plan(&["--frames", "3", "--replay", "steps.events"]),
        Ok(Plan::Window {
            script: path("steps.events"),
            frames: NonZeroU32::new(3),
            serial: None,
            card: None
        })
    );
    assert_eq!(
        plan(&["--frames", "1"]),
        Ok(Plan::Window {
            script: None,
            frames: NonZeroU32::new(1),
            serial: None,
            card: None
        })
    );
    assert_eq!(
        plan(&["--serial", "knob sim.sock"]),
        Ok(Plan::Window {
            script: None,
            frames: None,
            serial: path("knob sim.sock"),
            card: None
        })
    );
    assert_eq!(
        plan(&["--card", "my card"]),
        Ok(Plan::Window {
            script: None,
            frames: None,
            serial: None,
            card: path("my card")
        })
    );
}

#[test]
fn a_file_to_write_makes_an_export_in_any_order_of_the_options() {
    let expected = Ok(Plan::Export(Export {
        script: PathBuf::from("steps.events"),
        png: path("target/a frame.png"),
        raw: path("frame.raw"),
        log: path("outputs.log"),
    }));
    let options = [
        ["--replay", "steps.events"],
        ["--png", "target/a frame.png"],
        ["--raw", "frame.raw"],
        ["--log", "outputs.log"],
    ];
    for start in 0..options.len() {
        let rotated: Vec<&str> = (0..options.len())
            .flat_map(|offset| options[(start + offset) % options.len()])
            .collect();
        assert_eq!(plan(&rotated), expected, "{rotated:?}");
        let reversed: Vec<&str> = options
            .iter()
            .rev()
            .cycle()
            .skip(start)
            .take(options.len())
            .flatten()
            .copied()
            .collect();
        assert_eq!(plan(&reversed), expected, "{reversed:?}");
    }
    assert_eq!(
        plan(&["--log", "outputs.log", "--replay", "steps.events"]),
        Ok(Plan::Export(Export {
            script: PathBuf::from("steps.events"),
            png: None,
            raw: None,
            log: path("outputs.log"),
        }))
    );
}

#[test]
fn a_request_for_help_wins_over_every_other_argument() {
    let lists: &[&[&str]] = &[
        &["--help"],
        &["-h"],
        &["--png", "frame.png", "--help"],
        &["--unknown", "-h"],
        &["--png", "--help"],
    ];
    for arguments in lists {
        assert_eq!(plan(arguments), Ok(Plan::Help), "{arguments:?}");
    }
    for option in [
        "--replay", "--frames", "--png", "--raw", "--log", "--help", "-h",
    ] {
        assert!(HELP.contains(option), "the help text lacks {option}");
    }
}

#[test]
fn a_loopback_address_serves_the_panel_to_a_browser_with_the_options_of_the_window() {
    assert_eq!(
        plan(&[
            "--browser",
            "127.0.0.1:8466",
            "--replay",
            "desk steps.events",
            "--card",
            "card",
        ]),
        Ok(Plan::Browser {
            address: ([127, 0, 0, 1], 8466).into(),
            script: path("desk steps.events"),
            serial: None,
            card: path("card"),
        })
    );
    assert!(matches!(
        plan(&["--browser", "[::1]:0"]),
        Ok(Plan::Browser { .. })
    ));
}

#[test]
fn a_browser_takes_a_loopback_address_and_no_file_or_frame_limit() {
    for address in [
        "0.0.0.0:8466",
        "192.168.1.20:8466",
        "localhost:8466",
        "8466",
    ] {
        assert_eq!(
            plan(&["--browser", address]),
            Err(PlanFault::Loopback),
            "{address}"
        );
    }
    assert_eq!(
        plan(&["--browser", "127.0.0.1:8466", "--frames", "3"]),
        Err(PlanFault::NeedsWindow("--frames"))
    );
    assert_eq!(
        plan(&[
            "--browser",
            "127.0.0.1:8466",
            "--replay",
            "desk steps.events",
            "--png",
            "last.png",
        ]),
        Err(PlanFault::NeedsWindow("--browser"))
    );
}

#[test]
fn each_listed_option_takes_a_value_and_the_help_text_names_it() {
    for option in OPTIONS {
        assert!(HELP.contains(option), "the help text lacks {option}");
        assert_eq!(plan(&[option]), Err(PlanFault::Missing(option)), "{option}");
    }
}

#[test]
fn a_faulty_list_of_arguments_fails_with_its_reason() {
    let cases: &[(&[&str], PlanFault)] = &[
        (&["--unknown"], PlanFault::Unknown("--unknown".to_owned())),
        (
            &["steps.events"],
            PlanFault::Unknown("steps.events".to_owned()),
        ),
        (&["--replay"], PlanFault::Missing("--replay")),
        (&["--png"], PlanFault::Missing("--png")),
        (&["--frames"], PlanFault::Missing("--frames")),
        (
            &["--png", "--replay", "steps.events"],
            PlanFault::Missing("--png"),
        ),
        (
            &["--replay", "one.events", "--replay", "two.events"],
            PlanFault::Repeated("--replay"),
        ),
        (
            &["--raw", "a.raw", "--replay", "s.events", "--raw", "b.raw"],
            PlanFault::Repeated("--raw"),
        ),
        (&["--frames", "0"], PlanFault::Malformed("--frames")),
        (&["--frames", "three"], PlanFault::Malformed("--frames")),
        (&["--frames", "+3"], PlanFault::Malformed("--frames")),
        (
            &["--frames", "99999999999"],
            PlanFault::Malformed("--frames"),
        ),
        (&["--png", "frame.png"], PlanFault::NeedsScript("--png")),
        (&["--raw", "frame.raw"], PlanFault::NeedsScript("--raw")),
        (&["--log", "outputs.log"], PlanFault::NeedsScript("--log")),
        (
            &["--replay", "s.events", "--png", "f.png", "--frames", "2"],
            PlanFault::NeedsWindow("--frames"),
        ),
        (
            &[
                "--replay", "s.events", "--log", "o.log", "--serial", "s.sock",
            ],
            PlanFault::NeedsWindow("--serial"),
        ),
        (
            &["--replay", "s.events", "--png", "f.png", "--card", "card"],
            PlanFault::NeedsWindow("--card"),
        ),
        (&["--serial"], PlanFault::Missing("--serial")),
    ];
    for (arguments, fault) in cases {
        assert_eq!(plan(arguments), Err(fault.clone()), "{arguments:?}");
    }
}

#[test]
fn each_fault_names_its_cause_for_a_person() {
    for (fault, text) in [
        (
            PlanFault::Unknown("--unknown".to_owned()),
            "unknown option: --unknown",
        ),
        (PlanFault::Missing("--png"), "--png needs a value"),
        (PlanFault::Repeated("--raw"), "--raw appears twice"),
        (
            PlanFault::Malformed("--frames"),
            "--frames takes a whole number from 1",
        ),
        (PlanFault::NeedsScript("--log"), "--log needs --replay"),
        (
            PlanFault::NeedsWindow("--frames"),
            "--frames applies to a run with a window",
        ),
    ] {
        assert_eq!(fault.to_string(), text);
    }
}

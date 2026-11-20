#![cfg(unix)]

use std::{ffi::OsStr, os::unix::ffi::OsStrExt, process::Command};

#[test]
fn an_argument_that_isnt_utf8_fails_with_a_usage_fault_instead_of_a_panic() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_knobctl"))
        .args(["--simulator", "/nonexistent-p4knob-socket", "wifi"])
        .arg(OsStr::from_bytes(b"net\xFF"))
        .output()?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{diagnostic}");
    assert!(diagnostic.contains("isn't UTF-8"), "{diagnostic}");
    assert!(!diagnostic.contains("panicked"), "{diagnostic}");
    Ok(())
}

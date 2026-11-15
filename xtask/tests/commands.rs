use std::process::Command;

#[test]
fn an_unknown_command_fails_with_the_supported_commands() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("missing-command")
        .output()?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        diagnostic.contains("unknown command: missing-command"),
        "{diagnostic}"
    );
    assert!(diagnostic.contains("check"), "{diagnostic}");
    Ok(())
}

#[test]
fn a_missing_command_fails_instead_of_succeeding_silently() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask")).output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing command"));
    Ok(())
}

#[test]
fn surplus_arguments_are_rejected() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["docs", "surplus"])
        .output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unexpected argument: surplus"));
    Ok(())
}

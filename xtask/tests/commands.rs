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
fn the_probe_fails_before_building_without_an_emulator() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("firmware-probe")
        .env("P4KNOB_EMULATOR", "/nonexistent/qemu-system-riscv32")
        .output()?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        diagnostic.contains("/nonexistent/qemu-system-riscv32"),
        "{diagnostic}"
    );
    assert!(diagnostic.contains("P4KNOB_EMULATOR"), "{diagnostic}");
    assert!(
        !String::from_utf8_lossy(&output.stdout).contains("phase=firmware"),
        "the probe built firmware before it checked the emulator"
    );
    Ok(())
}

#[test]
fn the_assets_command_takes_check_as_its_one_argument() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["assets", "wrong"])
        .output()?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        diagnostic.contains("unknown command: assets wrong"),
        "{diagnostic}"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["assets", "check", "surplus"])
        .output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unexpected argument: surplus"));
    Ok(())
}

#[test]
fn the_traces_command_takes_check_as_its_one_argument() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["traces", "wrong"])
        .output()?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        diagnostic.contains("unknown command: traces wrong"),
        "{diagnostic}"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["traces", "check", "surplus"])
        .output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unexpected argument: surplus"));
    Ok(())
}

#[test]
fn the_trace_check_fails_without_a_compiler_instead_of_passing() -> std::io::Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let fetched = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["sources", "fetch"])
        .current_dir(root)
        .output()?;
    assert!(
        fetched.status.success(),
        "the check retrieves absent sources with `curl` before any compiler runs: {}",
        String::from_utf8_lossy(&fetched.stderr)
    );
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["traces", "check"])
        .current_dir(root)
        .env("PATH", "")
        .output()?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(diagnostic.contains("error: cc: "), "{diagnostic}");
    Ok(())
}

#[test]
fn the_simulator_argument_check_takes_no_argument() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["sim-arguments", "surplus"])
        .output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unexpected argument: surplus"));
    Ok(())
}

#[test]
fn the_simulator_argument_check_fails_without_the_command_runner_instead_of_passing()
-> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("sim-arguments")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .env("PATH", "")
        .output()?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(diagnostic.contains("error: just: "), "{diagnostic}");
    Ok(())
}

#[test]
fn the_fresh_check_takes_one_revision_at_most() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["fresh-check", "HEAD", "surplus"])
        .output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unexpected argument: surplus"));
    Ok(())
}

#[test]
fn the_fresh_check_refuses_an_unknown_revision_before_the_gate_runs() -> std::io::Result<()> {
    let revision = "refs/heads/p4knob-fresh-check-without-a-branch";
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["fresh-check", revision])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .output()?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(diagnostic.contains("git rev-parse"), "{diagnostic}");
    assert!(diagnostic.contains(revision), "{diagnostic}");
    assert!(
        !String::from_utf8_lossy(&output.stdout).contains("program=mise"),
        "the gate ran without a worktree"
    );
    Ok(())
}

#[test]
fn the_container_step_refuses_a_digest_of_other_covered_files_before_its_tool()
-> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["verify-container", "fuzz", "0"])
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .env("P4KNOB_COVERED_SHA256", "0".repeat(64))
        .output()?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(diagnostic.contains("the host hashed"), "{diagnostic}");
    assert!(
        !String::from_utf8_lossy(&output.stdout).contains("phase=command"),
        "a tool ran before the comparison"
    );
    Ok(())
}

#[test]
fn the_assurance_gate_takes_no_argument() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["check-assurance", "surplus"])
        .output()?;
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unexpected argument: surplus"));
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

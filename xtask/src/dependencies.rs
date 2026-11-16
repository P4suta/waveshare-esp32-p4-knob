use crate::{TaskError, run};
use std::{env, fs, process::Command};

const ADVISORIES: &str = "https://github.com/RustSec/advisory-db";
const DATABASE_DIRECTORY: &str = "advisory-db-3157b0e258782691";
const GIT_SHA1_HEX_DIGITS: usize = 40;
const MANIFESTS: [&str; 3] = ["Cargo.toml", "firmware/Cargo.toml", "fuzz/Cargo.toml"];

pub fn check() -> Result<(), TaskError> {
    let reference = Command::new("git")
        .args(["ls-remote", ADVISORIES, "HEAD"])
        .output()
        .map_err(|error| TaskError(format!("git: {error}")))?;
    if !reference.status.success() {
        return Err(TaskError("cannot identify the RustSec snapshot".to_owned()));
    }
    let output = String::from_utf8(reference.stdout)
        .map_err(|error| TaskError(format!("advisory reference: {error}")))?;
    let commit = output
        .split_whitespace()
        .next()
        .filter(|commit| {
            commit.len() == GIT_SHA1_HEX_DIGITS
                && commit.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .ok_or_else(|| TaskError("invalid advisory reference".to_owned()))?;
    let root = env::current_dir()
        .map_err(|error| TaskError(format!("current directory: {error}")))?
        .join("target")
        .join(format!("advisories-{commit}"));
    let database = root.join(DATABASE_DIRECTORY);
    fs::create_dir_all(&root).map_err(|error| crate::at(&root, error))?;
    if !database.exists() {
        let destination = database
            .to_str()
            .ok_or_else(|| crate::at(&database, "path is not UTF-8"))?;
        run("git", &["clone", "--depth", "1", ADVISORIES, destination])?;
    }
    let head = Command::new("git")
        .arg("-C")
        .arg(&database)
        .args(["rev-parse", "HEAD"])
        .output()
        .map_err(|error| TaskError(format!("git: {error}")))?;
    if !head.status.success() || String::from_utf8_lossy(&head.stdout).trim() != commit {
        return Err(TaskError(
            "advisory snapshot changed while cloning; rerun the check".to_owned(),
        ));
    }
    println!("RustSec advisory snapshot: {commit}");
    for manifest in MANIFESTS {
        run("cargo", &["fetch", "--locked", "--manifest-path", manifest])?;
        let status = Command::new("cargo")
            .args([
                "deny",
                "--locked",
                "--offline",
                "--config",
                "deny.toml",
                "--manifest-path",
                manifest,
                "--all-features",
                "check",
                "--warn",
                "unmaintained",
                "advisories",
                "licenses",
                "bans",
                "sources",
            ])
            .env("P4KNOB_ADVISORY_DB", &root)
            .status()
            .map_err(|error| TaskError(format!("cargo deny: {error}")))?;
        if !status.success() {
            return Err(TaskError(format!("dependency check failed for {manifest}")));
        }
    }
    run(
        "gitleaks",
        &[
            "dir",
            "--redact",
            "--no-banner",
            "--report-format",
            "json",
            "--report-path",
            "target/secrets.json",
            ".",
        ],
    )?;
    println!(
        "Dependency vulnerability, license, ban, source, and secret checks passed for the {commit} advisory snapshot"
    );
    Ok(())
}

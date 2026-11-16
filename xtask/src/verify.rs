//! The bounded verification: the static check of its inventory, its image, and its runs inside that image.

use crate::{TaskError, at, run};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
use xtask::assurance::{self, Inventory, Sources, Suite, build_arguments, commands, harnesses};

const INVENTORY: &str = "verification/inventory.toml";
const DOCKERFILE: &str = "verification/Dockerfile";
const IMAGE_IDENTITY: &str = "target/verification-image.id";
const PROOFS: &str = "crates/device-core/src/proofs.rs";
const FUZZ_TARGETS: &str = "fuzz/fuzz_targets";
const CORE_TESTS: &str = "crates/device-core/tests";
const SHA256_HEX_DIGITS: usize = 64;
/// The limits of a run without the policy file of the dotfiles, which match the memory limit of that file.
const MEMORY: &str = "2048m";
const PROCESSORS: &str = "2";
const PROCESSES: &str = "256";
/// The seconds after which a run stops as inconclusive.
const RUN_SECONDS: &str = "7200";

fn inventory() -> Result<Inventory, TaskError> {
    let text = fs::read_to_string(INVENTORY).map_err(|error| at(Path::new(INVENTORY), error))?;
    assurance::inventory(&text).map_err(|fault| TaskError(format!("{INVENTORY}: {fault:?}")))
}

/// The stems of the Rust files of a directory, in name order.
fn stems(directory: &str) -> Result<Vec<String>, TaskError> {
    let path = Path::new(directory);
    let mut names = Vec::new();
    for entry in fs::read_dir(path).map_err(|error| at(path, error))? {
        let entry = entry.map_err(|error| at(path, error))?.path();
        if entry.extension().is_some_and(|extension| extension == "rs")
            && let Some(stem) = entry.file_stem().and_then(|stem| stem.to_str())
        {
            names.push(stem.to_owned());
        }
    }
    names.sort();
    Ok(names)
}

fn names(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

/// Compares the inventory with the harnesses, the fuzz targets, the files, and the tests of the checkout.
pub fn check() -> Result<(), TaskError> {
    let inventory = inventory()?;
    let proofs = fs::read_to_string(PROOFS).map_err(|error| at(Path::new(PROOFS), error))?;
    let proofs = harnesses(&proofs);
    let targets = stems(FUZZ_TARGETS)?;
    let tests = stems(CORE_TESTS)?;
    let files: Vec<&str> = inventory
        .mutation_files
        .iter()
        .filter(|file| Path::new(file).is_file())
        .map(String::as_str)
        .collect();

    Sources {
        harnesses: &names(&proofs),
        targets: &names(&targets),
        files: &files,
        tests: &names(&tests),
    }
    .check(&inventory)
    .map_err(|fault| TaskError(format!("{INVENTORY}: {fault:?}")))?;
    println!(
        "Assurance inventory names {} proofs, {} fuzz targets, {} mutated files, and {} interpreted tests",
        inventory.core_harnesses.len(),
        inventory.fuzz_targets.len(),
        inventory.mutation_files.len(),
        inventory.miri_tests.len()
    );
    Ok(())
}

/// Builds the verification image and records its identity.
pub fn image() -> Result<(), TaskError> {
    let arguments = build_arguments(&inventory()?);
    fs::create_dir_all("target").map_err(|error| at(Path::new("target"), error))?;
    let mut words = Vec::from(["build", "--iidfile", IMAGE_IDENTITY, "--file", DOCKERFILE]);
    words.extend(arguments.iter().map(String::as_str));
    words.push("verification");
    run("docker", &words)?;
    let identity =
        fs::read_to_string(IMAGE_IDENTITY).map_err(|error| at(Path::new(IMAGE_IDENTITY), error))?;
    println!("Verification image: {}", identity.trim());
    Ok(())
}

/// Runs each command of one suite in a container of its own, inside the verification image under the resource limits.
///
/// Each container takes the time limit of the policy for one command, so a long suite never meets that limit as a whole.
pub fn bounded(suite: Suite) -> Result<(), TaskError> {
    let image = image_identity()?;
    let count = commands(suite, &inventory()?).len();
    for index in 0..count {
        contained(suite, index, &image)?;
    }
    println!(
        "Suite {} passed in {count} containers of {image}",
        suite.name()
    );
    Ok(())
}

/// The identity of the built image, read once for a suite so that each of its containers runs the same image.
fn image_identity() -> Result<String, TaskError> {
    let identity = fs::read_to_string(IMAGE_IDENTITY).map_err(|_| {
        TaskError("no verification image; run `mise x -- just verification-image`".to_owned())
    })?;
    let image = identity.trim();
    if !image.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == SHA256_HEX_DIGITS && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    }) {
        return Err(TaskError(format!(
            "{IMAGE_IDENTITY} names no immutable image: {image}"
        )));
    }
    Ok(image.to_owned())
}

/// Runs one command of a suite inside the verification image under the resource limits.
fn contained(suite: Suite, index: usize, image: &str) -> Result<(), TaskError> {
    let index = index.to_string();
    let inner = [
        "env",
        "CARGO_TARGET_DIR=/tmp/p4knob-verification",
        "CARGO_INCREMENTAL=0",
        "cargo",
        "run",
        "--locked",
        "-p",
        "xtask",
        "--",
        "verify-container",
        suite.name(),
        &index,
    ];
    let policy = env::var_os("HOME")
        .map(PathBuf::from)
        .is_some_and(|home| home.join(".config/dotfiles/bounded-tools.toml").is_file());
    if policy {
        let mut words = Vec::from(["bounded", "run", "--image", image, "--project", ".", "--"]);
        words.extend(inner);
        return run("dotfiles", &words);
    }
    let project = env::current_dir().map_err(|error| TaskError(format!("project: {error}")))?;
    let mount = format!("type=bind,source={},target=/work", project.display());
    let mut words = Vec::from([
        "run",
        "--rm",
        "--init",
        "--memory",
        MEMORY,
        "--memory-swap",
        MEMORY,
        "--cpus",
        PROCESSORS,
        "--pids-limit",
        PROCESSES,
        "--mount",
        &mount,
        "--workdir",
        "/work",
        image,
        "timeout",
        RUN_SECONDS,
    ]);
    words.extend(inner);
    run("docker", &words)
}

/// Runs one tool command of a suite in the image.
pub fn inside(suite: Suite, index: usize) -> Result<(), TaskError> {
    let inventory = inventory()?;
    let all = commands(suite, &inventory);
    let command = all.get(index).ok_or_else(|| {
        TaskError(format!(
            "suite {} has {} commands and no command {index}",
            suite.name(),
            all.len()
        ))
    })?;
    let Some((program, arguments)) = command.split_first() else {
        return Err(TaskError(format!(
            "command {index} of suite {} is empty",
            suite.name()
        )));
    };
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    run(program, &arguments)
}

//! The plan of the bounded verification: the inventory that pins its selections and the tool commands that the pinned image runs.

/// The inventory of the bounded verification, relative to the root of the checkout.
pub const INVENTORY: &str = "verification/inventory.toml";

/// One suite of the bounded verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suite {
    Proofs,
    /// The mutants on the lines of the core that changed since the base commit of the inventory.
    Mutations,
    Fuzz,
    Miri,
    /// Every mutant of the mutation files, whose receipt names the commit that it covered.
    Campaign,
}

impl Suite {
    /// The suites whose receipts hold for the present checkout.
    pub const ALL: [Self; 4] = [Self::Proofs, Self::Mutations, Self::Fuzz, Self::Miri];
    /// Every suite that a command runs.
    pub const RUNNABLE: [Self; 5] = [
        Self::Proofs,
        Self::Mutations,
        Self::Fuzz,
        Self::Miri,
        Self::Campaign,
    ];

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::RUNNABLE
            .into_iter()
            .find(|suite| suite.name() == name)
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Proofs => "proofs",
            Self::Mutations => "mutations",
            Self::Fuzz => "fuzz",
            Self::Miri => "miri",
            Self::Campaign => "campaign",
        }
    }
}

/// What the inventory pins and selects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inventory {
    /// The dated nightly toolchain of the fuzzer and of the interpreter.
    pub nightly: String,
    /// The version of `kani-verifier` that the image installs.
    pub kani: String,
    pub cargo_mutants: String,
    pub cargo_fuzz: String,
    pub fuzz_runs: u32,
    pub fuzz_seed: u32,
    pub core_harnesses: Vec<String>,
    pub mutation_files: Vec<String>,
    /// The parts of the campaign, each of which one container runs within its time limit.
    pub mutation_shards: u32,
    /// The commit whose tree the last campaign covered, from which the mutation suite takes its diff.
    pub mutation_base: String,
    pub fuzz_targets: Vec<String>,
    /// The test targets of the core that the interpreter runs.
    pub miri_tests: Vec<String>,
}

/// Why an inventory or its sources fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryFault {
    Syntax(String),
    Version(i64),
    Missing(&'static str),
    Empty(&'static str),
    /// A field holds a value of another type or range.
    Value(&'static str),
    /// The inventory names something that the sources lack.
    Unknown {
        kind: &'static str,
        name: String,
    },
    /// The sources hold something that the inventory doesn't name.
    Unlisted {
        kind: &'static str,
        name: String,
    },
}

/// Reads an inventory.
///
/// # Errors
///
/// Returns the first fault of the syntax, the version, and the fields in order.
pub fn inventory(text: &str) -> Result<Inventory, InventoryFault> {
    let table: toml::Table =
        toml::from_str(text).map_err(|error| InventoryFault::Syntax(error.message().to_owned()))?;
    let version = table
        .get("version")
        .ok_or(InventoryFault::Missing("version"))?
        .as_integer()
        .ok_or(InventoryFault::Value("version"))?;
    if version != INVENTORY_VERSION {
        return Err(InventoryFault::Version(version));
    }
    let text_of = |field: &'static str| {
        table
            .get(field)
            .ok_or(InventoryFault::Missing(field))?
            .as_str()
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
            .ok_or(InventoryFault::Value(field))
    };
    let count_of = |field: &'static str| {
        table
            .get(field)
            .ok_or(InventoryFault::Missing(field))?
            .as_integer()
            .and_then(|count| u32::try_from(count).ok())
            .ok_or(InventoryFault::Value(field))
    };
    let list_of = |field: &'static str| {
        let names = table
            .get(field)
            .ok_or(InventoryFault::Missing(field))?
            .as_array()
            .ok_or(InventoryFault::Value(field))?
            .iter()
            .map(|name| {
                name.as_str()
                    .map(str::to_owned)
                    .ok_or(InventoryFault::Value(field))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if names.is_empty() {
            return Err(InventoryFault::Empty(field));
        }
        Ok(names)
    };
    Ok(Inventory {
        nightly: text_of("nightly")?,
        kani: text_of("kani")?,
        cargo_mutants: text_of("cargo_mutants")?,
        cargo_fuzz: text_of("cargo_fuzz")?,
        fuzz_runs: count_of("fuzz_runs")?,
        fuzz_seed: count_of("fuzz_seed")?,
        core_harnesses: list_of("core_harnesses")?,
        mutation_files: list_of("mutation_files")?,
        mutation_shards: count_of("mutation_shards").and_then(|shards| {
            (shards > 0)
                .then_some(shards)
                .ok_or(InventoryFault::Value("mutation_shards"))
        })?,
        mutation_base: text_of("mutation_base").and_then(|commit| {
            is_commit(&commit)
                .then_some(commit)
                .ok_or(InventoryFault::Value("mutation_base"))
        })?,
        fuzz_targets: list_of("fuzz_targets")?,
        miri_tests: list_of("miri_tests")?,
    })
}

/// The hexadecimal digits of a full commit name of Git.
const COMMIT_HEX_DIGITS: usize = 40;

/// Whether a text is the full name of a commit: 40 lowercase hexadecimal digits.
#[must_use]
pub fn is_commit(text: &str) -> bool {
    text.len() == COMMIT_HEX_DIGITS
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The build arguments that give the image the nightly toolchain and the version of each tool.
#[must_use]
pub fn build_arguments(inventory: &Inventory) -> Vec<String> {
    [
        ("NIGHTLY", &inventory.nightly),
        ("KANI_VERSION", &inventory.kani),
        ("CARGO_MUTANTS_VERSION", &inventory.cargo_mutants),
        ("CARGO_FUZZ_VERSION", &inventory.cargo_fuzz),
    ]
    .into_iter()
    .flat_map(|(name, value)| ["--build-arg".to_owned(), format!("{name}={value}")])
    .collect()
}

/// The layout of the inventory that this code reads.
const INVENTORY_VERSION: i64 = 1;
/// The crate whose proofs, mutants, and tests the suites run.
const CORE: &str = "device-core";
/// The module of the core that holds the harnesses, whose path an exact harness name takes.
const PROOF_MODULE: &str = "proofs";
/// The directory in the container that holds the corpus of each fuzz run.
///
/// A container starts with an empty directory, so the run count and the seed alone bound each run.
const CORPUS_ROOT: &str = "/tmp/p4knob-corpus";
/// The ignored directory of the checkout that keeps the outcomes of each mutation run after its container ends.
const MUTANTS_ROOT: &str = "target/mutants";
/// The lower bound of the test timeout of each mutant, in seconds.
///
/// Some mutants of the core slow their tests to 20 or 30 s before a test fails, and the default bound of 20 s reports them as timeouts.
const MUTANT_TEST_SECONDS: &str = "60";

/// The diff of the core sources since the base commit, which the runner writes before the container of the mutation suite.
pub const MUTATION_DIFF: &str = "target/mutants/base.diff";

fn command(words: &[&str]) -> Vec<String> {
    words.iter().map(|&word| word.to_owned()).collect()
}

/// A run of cargo-mutants over the mutation files with a selection of their mutants and an output directory.
fn mutants(inventory: &Inventory, selection: &[&str], output: &str) -> Vec<String> {
    let mut words = command(&[
        "cargo",
        "mutants",
        "--package",
        CORE,
        "--no-shuffle",
        "--gitignore",
        "true",
    ]);
    words.extend(command(selection));
    words.extend(command(&[
        "--minimum-test-timeout",
        MUTANT_TEST_SECONDS,
        "--output",
        output,
    ]));
    for file in &inventory.mutation_files {
        words.extend(["--file".to_owned(), file.clone()]);
    }
    words
}

/// The directories of the checkout that the runner makes before the first container of a suite.
///
/// cargo-mutants 27.1.0 makes the last component of its output path alone, so the parent of each output path has to exist first.
#[must_use]
pub const fn output_directories(suite: Suite) -> &'static [&'static str] {
    match suite {
        Suite::Mutations | Suite::Campaign => &[MUTANTS_ROOT],
        Suite::Proofs | Suite::Fuzz | Suite::Miri => &[],
    }
}

/// The tool commands that one suite runs inside the image, in order.
#[must_use]
pub fn commands(suite: Suite, inventory: &Inventory) -> Vec<Vec<String>> {
    let nightly = format!("+{}", inventory.nightly);
    match suite {
        Suite::Proofs => inventory
            .core_harnesses
            .iter()
            .map(|harness| {
                let qualified = format!("{PROOF_MODULE}::{harness}");
                command(&[
                    "cargo",
                    "kani",
                    "--package",
                    CORE,
                    "--harness",
                    &qualified,
                    "--exact",
                ])
            })
            .collect(),
        Suite::Mutations => Vec::from([mutants(
            inventory,
            &["--in-diff", MUTATION_DIFF],
            &format!("{MUTANTS_ROOT}/diff"),
        )]),
        Suite::Campaign => (0..inventory.mutation_shards)
            .map(|shard| {
                let part = format!("{shard}/{}", inventory.mutation_shards);
                mutants(
                    inventory,
                    &["--shard", &part, "--sharding", "round-robin"],
                    &format!("{MUTANTS_ROOT}/shard-{shard}"),
                )
            })
            .collect(),
        Suite::Fuzz => inventory
            .fuzz_targets
            .iter()
            .map(|target| {
                let corpus = format!("{CORPUS_ROOT}/{target}");
                let mut words = command(&[
                    "cargo",
                    &nightly,
                    "fuzz",
                    "run",
                    "--fuzz-dir",
                    "fuzz",
                    target,
                    &corpus,
                    "--",
                ]);
                words.push(format!("-runs={}", inventory.fuzz_runs));
                words.push(format!("-seed={}", inventory.fuzz_seed));
                words.push("-create_missing_dirs=1".to_owned());
                words
            })
            .collect(),
        Suite::Miri => inventory
            .miri_tests
            .iter()
            .map(|test| {
                command(&[
                    "cargo",
                    &nightly,
                    "miri",
                    "test",
                    "--package",
                    CORE,
                    "--test",
                    test,
                ])
            })
            .collect(),
    }
}

/// The names of the Kani harnesses of a proof file: each function that follows a `#[kani::proof]` attribute.
#[must_use]
pub fn harnesses(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut proof = false;
    for line in text.lines().map(str::trim) {
        if line == "#[kani::proof]" {
            proof = true;
        } else if proof && !line.starts_with("#[") {
            if let Some(name) = line
                .strip_prefix("fn ")
                .and_then(|rest| rest.split('(').next())
            {
                names.push(name.to_owned());
            }
            proof = false;
        }
    }
    names
}

/// The proof harnesses, fuzz targets, source files, and core tests that the checkout holds.
#[derive(Debug, Clone, Copy)]
pub struct Sources<'a> {
    pub harnesses: &'a [&'a str],
    pub targets: &'a [&'a str],
    /// The source files of the core outside its proof module, whose harnesses Kani checks and no test builds.
    pub files: &'a [&'a str],
    pub tests: &'a [&'a str],
}

impl Sources<'_> {
    /// Checks that the inventory names every harness, target, and mutable source file of the checkout and nothing that the checkout lacks.
    ///
    /// # Errors
    ///
    /// Returns the first harness, target, file, or test that one side names and the other lacks.
    pub fn check(&self, inventory: &Inventory) -> Result<(), InventoryFault> {
        let missing = |kind: &'static str, listed: &[String], present: &[&str]| {
            listed
                .iter()
                .find(|name| !present.contains(&name.as_str()))
                .map_or(Ok(()), |name| {
                    Err(InventoryFault::Unknown {
                        kind,
                        name: name.clone(),
                    })
                })
        };
        let unlisted = |kind: &'static str, listed: &[String], present: &[&str]| {
            present
                .iter()
                .find(|name| !listed.iter().any(|listed| listed == *name))
                .map_or(Ok(()), |name| {
                    Err(InventoryFault::Unlisted {
                        kind,
                        name: (*name).to_owned(),
                    })
                })
        };
        missing("harness", &inventory.core_harnesses, self.harnesses)?;
        unlisted("harness", &inventory.core_harnesses, self.harnesses)?;
        missing("fuzz target", &inventory.fuzz_targets, self.targets)?;
        unlisted("fuzz target", &inventory.fuzz_targets, self.targets)?;
        missing("mutation file", &inventory.mutation_files, self.files)?;
        unlisted("mutation file", &inventory.mutation_files, self.files)?;
        missing("core test", &inventory.miri_tests, self.tests)
    }
}

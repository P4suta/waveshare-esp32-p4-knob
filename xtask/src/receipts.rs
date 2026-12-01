//! The receipts of the bounded verification: what each run of a suite ran over, and the gate that compares each receipt with the checkout.

use crate::assurance::{INVENTORY, Inventory, Suite, commands, inventory, is_commit};
use sha2::{Digest, Sha256};
use std::{fmt, fs, io, path::Path};

/// The directory that holds the receipt of each suite.
pub const RECEIPTS: &str = "verification/receipts";
/// The layout of the receipts that this code writes and reads.
const RECEIPT_VERSION: i64 = 1;
/// The package of the core, whose proofs, mutants, and tests three suites run.
const CORE: &str = "crates/device-core";
/// The fuzz package, which a workspace of its own builds.
const FUZZ: &str = "fuzz";
/// The lockfile of the root workspace, which builds the core.
const CORE_LOCKFILE: &str = "Cargo.lock";
const FUZZ_LOCKFILE: &str = "fuzz/Cargo.lock";
/// The dependency tables of a manifest, which each table under `target` can also hold.
const DEPENDENCY_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];
const IMAGE_PREFIX: &str = "sha256:";
const SHA256_HEX_DIGITS: usize = 64;

/// The identity of a verification image: `sha256:` and 64 hexadecimal digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image(String);

impl Image {
    /// Reads an image identity, such as the one that `docker build --iidfile` writes.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        text.strip_prefix(IMAGE_PREFIX)
            .is_some_and(|digest| {
                digest.len() == SHA256_HEX_DIGITS
                    && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
            .then(|| Self(text.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How a run of a suite ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Every command of the suite passed.
    Pass,
    /// A command failed, and no later command ran.
    Fail,
}

impl Outcome {
    const ALL: [Self; 2] = [Self::Pass, Self::Fail];

    const fn word(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|outcome| outcome.word() == word)
    }
}

/// The tool versions that the inventory pins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tools {
    pub nightly: String,
    pub kani: String,
    pub cargo_mutants: String,
    pub cargo_fuzz: String,
}

impl Tools {
    #[must_use]
    pub fn of(inventory: &Inventory) -> Self {
        Self {
            nightly: inventory.nightly.clone(),
            kani: inventory.kani.clone(),
            cargo_mutants: inventory.cargo_mutants.clone(),
            cargo_fuzz: inventory.cargo_fuzz.clone(),
        }
    }

    fn fields(&self) -> [(&'static str, &str); 4] {
        [
            ("nightly", &self.nightly),
            ("kani", &self.kani),
            ("cargo_mutants", &self.cargo_mutants),
            ("cargo_fuzz", &self.cargo_fuzz),
        ]
    }
}

/// What a run of one suite ran over, and how it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub suite: Suite,
    pub outcome: Outcome,
    pub image: Image,
    /// The SHA-256 of the bytes of the inventory.
    pub inventory_sha256: String,
    /// The [`digest`] of the files that [`covered`] names for the suite.
    pub sources_sha256: String,
    /// The containers that the run started.
    pub containers: usize,
    pub tools: Tools,
    /// The commit whose tree a campaign covered, which the receipt of every other suite lacks.
    pub commit: Option<String>,
}

impl Receipt {
    /// The TOML text that [`parse`] reads back.
    #[must_use]
    pub fn text(&self) -> String {
        let name = self.suite.name();
        let quoted = |text: &str| toml::Value::String(text.to_owned()).to_string();
        let tools: String = self
            .tools
            .fields()
            .into_iter()
            .map(|(field, version)| format!("{field} = {}\n", quoted(version)))
            .collect();
        let commit = self
            .commit
            .as_deref()
            .map(|commit| format!("commit = {}\n", quoted(commit)))
            .unwrap_or_default();
        format!(
            "# `mise x -- just {name}` writes this receipt, and `mise x -- just check-assurance` compares it with the checkout.\nversion = {RECEIPT_VERSION}\nsuite = {}\nresult = {}\nimage = {}\ninventory_sha256 = {}\nsources_sha256 = {}\ncontainers = {}\n{commit}\n[tools]\n{tools}",
            quoted(name),
            quoted(self.outcome.word()),
            quoted(self.image.as_str()),
            quoted(&self.inventory_sha256),
            quoted(&self.sources_sha256),
            self.containers,
        )
    }
}

/// A file of the checkout that the code can't read, or a manifest or an inventory that it can't use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckoutFault {
    /// The path relative to the root of the checkout.
    pub path: String,
    pub reason: String,
}

impl fmt::Display for CheckoutFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path, self.reason)
    }
}

fn fault(path: &str, reason: impl fmt::Display) -> CheckoutFault {
    CheckoutFault {
        path: path.to_owned(),
        reason: reason.to_string(),
    }
}

/// Why the receipt of a suite doesn't hold for the checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceiptFault {
    /// The checkout holds no receipt of the suite.
    Missing,
    Checkout(CheckoutFault),
    /// The receipt isn't TOML.
    Syntax(String),
    /// The receipt has another layout than this code reads.
    Version(i64),
    /// The receipt lacks a field or holds a value of another type or form.
    Field(&'static str),
    /// The receipt belongs to another suite.
    Suite(Suite),
    /// The receipt records a failed run.
    Failed,
    /// The suite ran over another inventory.
    Inventory {
        recorded: String,
        current: String,
    },
    /// The suite ran over other covered files.
    Sources {
        recorded: String,
        current: String,
    },
    /// The receipt names other tool versions than the inventory.
    Tools,
    /// The suite ran another count of containers than the inventory gives it commands.
    Containers {
        recorded: usize,
        current: usize,
    },
    /// The campaign covered another commit than the base that the inventory names.
    Base {
        recorded: String,
        current: String,
    },
    /// The campaign covered a commit outside the history of the checkout.
    Unreachable(String),
    /// The history of the checkout can't answer a question about the commit of the campaign.
    History(String),
}

/// A suite whose receipt doesn't hold, with the cause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub suite: Suite,
    pub fault: ReceiptFault,
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.suite.name();
        match &self.fault {
            ReceiptFault::Missing => write!(
                formatter,
                "suite {name} has no receipt at {}",
                receipt_path(self.suite)
            )?,
            ReceiptFault::Checkout(fault) => {
                return write!(formatter, "suite {name} can't be checked: {fault}");
            }
            ReceiptFault::Syntax(message) => write!(
                formatter,
                "suite {name} has a receipt that isn't TOML: {message}"
            )?,
            ReceiptFault::Version(version) => write!(
                formatter,
                "suite {name} has a receipt of layout {version}, and the gate reads layout {RECEIPT_VERSION}"
            )?,
            ReceiptFault::Field(field) => write!(
                formatter,
                "suite {name} has a receipt without a valid `{field}`"
            )?,
            ReceiptFault::Suite(other) => write!(
                formatter,
                "suite {name} has the receipt of suite {}",
                other.name()
            )?,
            ReceiptFault::Failed => {
                write!(formatter, "suite {name} has the receipt of a failed run")?;
            }
            ReceiptFault::Inventory { recorded, current } => write!(
                formatter,
                "suite {name} ran over an inventory with the SHA-256 {recorded}, and the inventory now has {current}"
            )?,
            ReceiptFault::Sources { recorded, current } => write!(
                formatter,
                "suite {name} ran over covered files with the digest {recorded}, and their digest is now {current}"
            )?,
            ReceiptFault::Tools => write!(
                formatter,
                "suite {name} has a receipt with other tool versions than the inventory"
            )?,
            ReceiptFault::Containers { recorded, current } => write!(
                formatter,
                "suite {name} ran {recorded} containers, and the inventory gives it {current} commands"
            )?,
            ReceiptFault::Base { recorded, current } => write!(
                formatter,
                "suite {name} covered commit {recorded}, and the inventory names {current} as the base"
            )?,
            ReceiptFault::Unreachable(commit) => write!(
                formatter,
                "suite {name} covered commit {commit}, which the history of the checkout lacks"
            )?,
            ReceiptFault::History(reason) => write!(
                formatter,
                "suite {name} can't be compared with the history: {reason}"
            )?,
        }
        write!(formatter, "; run `mise x -- just {name}`")
    }
}

/// Why a run of a suite wrote no receipt of a pass.
#[derive(Debug)]
pub enum RunFault<E> {
    Checkout(CheckoutFault),
    /// A command failed, and the receipt records the failure unless writing it failed too.
    Command {
        index: usize,
        error: E,
        unwritten: Option<CheckoutFault>,
    },
    /// The inventory or the covered files changed during the run.
    Changed,
    /// Every command passed, and the write of the receipt failed.
    Write(CheckoutFault),
}

impl<E: fmt::Display> fmt::Display for RunFault<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Checkout(fault) => write!(formatter, "the checkout can't be read: {fault}"),
            Self::Command {
                index,
                error,
                unwritten: None,
            } => write!(
                formatter,
                "command {index} failed, and the receipt records the failure: {error}"
            ),
            Self::Command {
                index,
                error,
                unwritten: Some(fault),
            } => write!(
                formatter,
                "command {index} failed: {error}; the write of its failure receipt failed too: {fault}"
            ),
            Self::Changed => formatter.write_str(
                "the inventory or the covered files changed during the run, so the run wrote no receipt",
            ),
            Self::Write(fault) => write!(
                formatter,
                "every command passed, and the write of the receipt failed: {fault}"
            ),
        }
    }
}

/// The path of the receipt of a suite, relative to the root of the checkout.
#[must_use]
pub fn receipt_path(suite: Suite) -> String {
    format!("{RECEIPTS}/{}.toml", suite.name())
}

/// The files whose bytes decide the outcome of a suite, relative to the root of the checkout, in byte order.
///
/// A suite covers each package that its commands build, with the path dependencies of each package.
/// A package brings its manifest, its build script, and the Rust files under its `src` directory.
/// The mutation suite adds every test of the core, the interpreter the core tests that the inventory names, and the fuzz suite the targets that the inventory names.
/// A suite also covers the lockfile of its workspace once one of its packages takes a dependency without a path.
///
/// # Errors
///
/// Returns the first manifest without readable TOML or with a dependency that the set can't follow, and the first unreadable directory.
pub fn covered(
    root: &Path,
    suite: Suite,
    inventory: &Inventory,
) -> Result<Vec<String>, CheckoutFault> {
    let (package, lockfile) = match suite {
        Suite::Proofs | Suite::Mutations | Suite::Miri | Suite::Campaign => (CORE, CORE_LOCKFILE),
        Suite::Fuzz => (FUZZ, FUZZ_LOCKFILE),
    };
    let mut files = Vec::new();
    if packages(root, package, &mut files)? {
        files.push(lockfile.to_owned());
    }
    match suite {
        Suite::Proofs => {}
        Suite::Mutations | Suite::Campaign => {
            rust_files(root, &format!("{CORE}/tests"), &mut files)?;
        }
        Suite::Miri => files.extend(
            inventory
                .miri_tests
                .iter()
                .map(|test| format!("{CORE}/tests/{test}.rs")),
        ),
        Suite::Fuzz => files.extend(
            inventory
                .fuzz_targets
                .iter()
                .map(|target| format!("{FUZZ}/fuzz_targets/{target}.rs")),
        ),
    }
    files.sort();
    files.dedup();
    Ok(files)
}

/// Adds the files of a package and of its path dependencies, and returns whether one of them takes a dependency without a path.
fn packages(root: &Path, first: &str, files: &mut Vec<String>) -> Result<bool, CheckoutFault> {
    let mut pending = Vec::from([first.to_owned()]);
    let mut seen: Vec<String> = Vec::new();
    let mut registry = false;
    while let Some(package) = pending.pop() {
        if seen.contains(&package) {
            continue;
        }
        let manifest = format!("{package}/Cargo.toml");
        let text =
            fs::read_to_string(root.join(&manifest)).map_err(|error| fault(&manifest, error))?;
        let table: toml::Table =
            toml::from_str(&text).map_err(|error| fault(&manifest, error.message()))?;
        for (name, dependency) in dependencies(&table) {
            match dependency_path(name, dependency).map_err(|reason| fault(&manifest, reason))? {
                Some(relative) => pending.push(joined(&package, relative).ok_or_else(|| {
                    fault(
                        &manifest,
                        format!("dependency `{name}` leaves the checkout"),
                    )
                })?),
                None => registry = true,
            }
        }
        files.push(manifest);
        let script = format!("{package}/build.rs");
        if root.join(&script).is_file() {
            files.push(script);
        }
        rust_files(root, &format!("{package}/src"), files)?;
        seen.push(package);
    }
    Ok(registry)
}

/// Each dependency of a manifest with its name, from the plain tables and from each table under `target`.
fn dependencies(manifest: &toml::Table) -> Vec<(&str, &toml::Value)> {
    let targets = manifest
        .get("target")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(|targets| targets.values().filter_map(toml::Value::as_table));
    std::iter::once(manifest)
        .chain(targets)
        .flat_map(|table| {
            DEPENDENCY_TABLES
                .iter()
                .filter_map(|name| table.get(*name).and_then(toml::Value::as_table))
        })
        .flat_map(|dependencies| {
            dependencies
                .iter()
                .map(|(name, dependency)| (name.as_str(), dependency))
        })
        .collect()
}

/// The path of a dependency, or none for a dependency from a registry or a repository.
fn dependency_path<'a>(name: &str, dependency: &'a toml::Value) -> Result<Option<&'a str>, String> {
    let Some(fields) = dependency.as_table() else {
        return dependency
            .as_str()
            .map(|_| None)
            .ok_or_else(|| format!("dependency `{name}` is neither a version nor a table"));
    };
    if let Some(path) = fields.get("path") {
        return path
            .as_str()
            .map(Some)
            .ok_or_else(|| format!("the path of dependency `{name}` isn't text"));
    }
    if fields.contains_key("workspace") {
        return Err(format!(
            "dependency `{name}` takes its source from the workspace, which the covered files don't follow"
        ));
    }
    Ok(None)
}

/// A relative path joined to a directory of the checkout, or none for a path that leaves the checkout.
fn joined(directory: &str, relative: &str) -> Option<String> {
    if relative.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = directory.split('/').collect();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Adds every Rust file under a directory of the checkout, and nothing for a directory that the checkout lacks.
fn rust_files(root: &Path, directory: &str, files: &mut Vec<String>) -> Result<(), CheckoutFault> {
    let entries = match fs::read_dir(root.join(directory)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(fault(directory, error)),
    };
    for entry in entries {
        let entry = entry.map_err(|error| fault(directory, error))?;
        let name = entry.file_name();
        let name = name
            .to_str()
            .ok_or_else(|| fault(directory, "a file name isn't UTF-8"))?;
        let path = format!("{directory}/{name}");
        let kind = entry.file_type().map_err(|error| fault(&path, error))?;
        if kind.is_dir() {
            rust_files(root, &path, files)?;
        } else if !kind.is_file() {
            return Err(fault(
                &path,
                "a covered directory holds files and directories alone",
            ));
        } else if Path::new(name)
            .extension()
            .is_some_and(|extension| extension == "rs")
        {
            files.push(path);
        }
    }
    Ok(())
}

/// The SHA-256 over each path in byte order with its file.
///
/// For each path, the length of the path, the path, the length of the file, and the bytes of the file follow each other.
/// Each length takes eight little-endian bytes.
///
/// # Errors
///
/// Returns the first unreadable file.
pub fn digest(root: &Path, paths: &[String]) -> Result<String, CheckoutFault> {
    let mut sorted: Vec<&String> = paths.iter().collect();
    sorted.sort();
    sorted.dedup();
    let mut hasher = Sha256::new();
    for path in sorted {
        let bytes = fs::read(root.join(path)).map_err(|error| fault(path, error))?;
        hasher.update(length(path.len()));
        hasher.update(path.as_bytes());
        hasher.update(length(bytes.len()));
        hasher.update(&bytes);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn length(count: usize) -> [u8; 8] {
    (count as u64).to_le_bytes()
}

fn is_sha256(text: &str) -> bool {
    text.len() == SHA256_HEX_DIGITS
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Reads a receipt.
///
/// # Errors
///
/// Returns the first fault of the syntax, the layout, and the fields in their order.
pub fn parse(text: &str) -> Result<Receipt, ReceiptFault> {
    let table: toml::Table =
        toml::from_str(text).map_err(|error| ReceiptFault::Syntax(error.message().to_owned()))?;
    let version = table
        .get("version")
        .and_then(toml::Value::as_integer)
        .ok_or(ReceiptFault::Field("version"))?;
    if version != RECEIPT_VERSION {
        return Err(ReceiptFault::Version(version));
    }
    let text_of = |field: &'static str| {
        table
            .get(field)
            .and_then(toml::Value::as_str)
            .ok_or(ReceiptFault::Field(field))
    };
    let digest_of = |field: &'static str| {
        text_of(field).and_then(|digest| {
            is_sha256(digest)
                .then(|| digest.to_owned())
                .ok_or(ReceiptFault::Field(field))
        })
    };
    let suite =
        text_of("suite").and_then(|name| Suite::parse(name).ok_or(ReceiptFault::Field("suite")))?;
    let outcome = text_of("result")
        .and_then(|word| Outcome::parse(word).ok_or(ReceiptFault::Field("result")))?;
    let image = text_of("image")
        .and_then(|identity| Image::parse(identity).ok_or(ReceiptFault::Field("image")))?;
    let inventory_sha256 = digest_of("inventory_sha256")?;
    let sources_sha256 = digest_of("sources_sha256")?;
    let containers = table
        .get("containers")
        .and_then(toml::Value::as_integer)
        .and_then(|count| usize::try_from(count).ok())
        .filter(|count| *count > 0)
        .ok_or(ReceiptFault::Field("containers"))?;
    let tools = table.get("tools").and_then(toml::Value::as_table);
    let tool = |name: &str, field: &'static str| {
        tools
            .and_then(|tools| tools.get(name))
            .and_then(toml::Value::as_str)
            .filter(|version| !version.is_empty())
            .map(str::to_owned)
            .ok_or(ReceiptFault::Field(field))
    };
    // A campaign names the commit that it covered, and no other suite names one.
    let commit = match (suite, table.get("commit")) {
        (Suite::Campaign, Some(commit)) => Some(
            commit
                .as_str()
                .filter(|commit| is_commit(commit))
                .map(str::to_owned)
                .ok_or(ReceiptFault::Field("commit"))?,
        ),
        (Suite::Campaign, None) | (_, Some(_)) => return Err(ReceiptFault::Field("commit")),
        (_, None) => None,
    };
    Ok(Receipt {
        suite,
        outcome,
        image,
        inventory_sha256,
        sources_sha256,
        containers,
        tools: Tools {
            nightly: tool("nightly", "tools.nightly")?,
            kani: tool("kani", "tools.kani")?,
            cargo_mutants: tool("cargo_mutants", "tools.cargo_mutants")?,
            cargo_fuzz: tool("cargo_fuzz", "tools.cargo_fuzz")?,
        },
        commit,
    })
}

/// The inventory of a checkout with the digests that a receipt of one suite records.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Inputs {
    inventory: Inventory,
    inventory_sha256: String,
    sources_sha256: String,
}

fn inputs(root: &Path, suite: Suite) -> Result<Inputs, CheckoutFault> {
    let bytes = fs::read(root.join(INVENTORY)).map_err(|error| fault(INVENTORY, error))?;
    let text = std::str::from_utf8(&bytes).map_err(|error| fault(INVENTORY, error))?;
    let inventory = inventory(text).map_err(|error| fault(INVENTORY, format!("{error:?}")))?;
    let sources_sha256 = digest(root, &covered(root, suite, &inventory)?)?;
    Ok(Inputs {
        inventory_sha256: format!("{:x}", Sha256::digest(&bytes)),
        inventory,
        sources_sha256,
    })
}

/// Compares the receipt of a suite with the checkout, and gives the receipt of a pass that holds.
///
/// # Errors
///
/// Returns the first fault in this order: no receipt, an unreadable receipt or checkout, a receipt of another suite, and a failed run.
/// After those come another inventory, other covered files, other tool versions, and another count of containers.
pub fn check(root: &Path, suite: Suite) -> Result<Receipt, Refusal> {
    let refuse = |fault| Refusal { suite, fault };
    let receipt = passed_receipt(root, suite)?;
    let present = inputs(root, suite).map_err(|fault| refuse(ReceiptFault::Checkout(fault)))?;
    if receipt.inventory_sha256 != present.inventory_sha256 {
        return Err(refuse(ReceiptFault::Inventory {
            recorded: receipt.inventory_sha256,
            current: present.inventory_sha256,
        }));
    }
    if receipt.sources_sha256 != present.sources_sha256 {
        return Err(refuse(ReceiptFault::Sources {
            recorded: receipt.sources_sha256,
            current: present.sources_sha256,
        }));
    }
    if receipt.tools != Tools::of(&present.inventory) {
        return Err(refuse(ReceiptFault::Tools));
    }
    let count = commands(suite, &present.inventory).len();
    if receipt.containers != count {
        return Err(refuse(ReceiptFault::Containers {
            recorded: receipt.containers,
            current: count,
        }));
    }
    Ok(receipt)
}

/// The history of the checkout, which the gate asks about the commit of a campaign.
pub trait History {
    /// Whether the commit lies in the history of the checkout.
    ///
    /// # Errors
    ///
    /// Returns why the history can't answer.
    fn contains(&self, commit: &str) -> Result<bool, String>;

    /// The bytes of the inventory at the commit.
    ///
    /// # Errors
    ///
    /// Returns why the history can't give them.
    fn inventory_at(&self, commit: &str) -> Result<Vec<u8>, String>;
}

/// Compares the receipt of the campaign with the base commit that the inventory names, and gives the receipt of a pass that holds.
///
/// The campaign covered the tree of its commit, so later edits of the checkout keep it.
///
/// # Errors
///
/// Returns the first fault in this order: no receipt, an unreadable receipt or checkout, a receipt of another suite, and a failed run.
/// After those come another commit than the base, a commit outside the history, another inventory at that commit, and other tool versions.
pub fn check_campaign(root: &Path, history: &impl History) -> Result<Receipt, Refusal> {
    let refuse = |fault| Refusal {
        suite: Suite::Campaign,
        fault,
    };
    let receipt = passed_receipt(root, Suite::Campaign)?;
    let present = inputs(root, Suite::Campaign)
        .map_err(|fault| refuse(ReceiptFault::Checkout(fault)))?
        .inventory;
    let commit = receipt
        .commit
        .clone()
        .ok_or_else(|| refuse(ReceiptFault::Field("commit")))?;
    if commit != present.mutation_base {
        return Err(refuse(ReceiptFault::Base {
            recorded: commit,
            current: present.mutation_base,
        }));
    }
    if !history
        .contains(&commit)
        .map_err(|reason| refuse(ReceiptFault::History(reason)))?
    {
        return Err(refuse(ReceiptFault::Unreachable(commit)));
    }
    let then = history
        .inventory_at(&commit)
        .map_err(|reason| refuse(ReceiptFault::History(reason)))?;
    let then = format!("{:x}", Sha256::digest(&then));
    if receipt.inventory_sha256 != then {
        return Err(refuse(ReceiptFault::Inventory {
            recorded: receipt.inventory_sha256,
            current: then,
        }));
    }
    if receipt.tools != Tools::of(&present) {
        return Err(refuse(ReceiptFault::Tools));
    }
    Ok(receipt)
}

/// The receipt of a pass of a suite, read from the checkout.
fn passed_receipt(root: &Path, suite: Suite) -> Result<Receipt, Refusal> {
    let refuse = |fault| Refusal { suite, fault };
    let path = receipt_path(suite);
    let text = match fs::read_to_string(root.join(&path)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(refuse(ReceiptFault::Missing));
        }
        Err(error) => return Err(refuse(ReceiptFault::Checkout(fault(&path, error)))),
    };
    let receipt = parse(&text).map_err(refuse)?;
    if receipt.suite != suite {
        return Err(refuse(ReceiptFault::Suite(receipt.suite)));
    }
    match receipt.outcome {
        Outcome::Pass => Ok(receipt),
        Outcome::Fail => Err(refuse(ReceiptFault::Failed)),
    }
}

/// Runs each command of a suite through `command`, and writes the receipt of the run.
///
/// The receipt takes the digests from before the first command, and `command` receives the index of the command and the digest of the covered files, so that its container can compare that digest with the files that it reads.
/// A campaign also records the commit whose tree it covers.
/// A failed command writes the receipt of a failure, so a pass over the same digests stops holding.
/// A run whose inventory or covered files change writes nothing.
///
/// # Errors
///
/// Returns an unreadable checkout, the first failed command, a change during the run, and a failed write of the receipt.
pub fn run<E>(
    root: &Path,
    suite: Suite,
    image: &Image,
    commit: Option<String>,
    mut command: impl FnMut(usize, &str) -> Result<(), E>,
) -> Result<Receipt, RunFault<E>> {
    let before = inputs(root, suite).map_err(RunFault::Checkout)?;
    let count = commands(suite, &before.inventory).len();
    let receipt = |outcome, containers| Receipt {
        suite,
        outcome,
        image: image.clone(),
        inventory_sha256: before.inventory_sha256.clone(),
        sources_sha256: before.sources_sha256.clone(),
        containers,
        tools: Tools::of(&before.inventory),
        commit: commit.clone(),
    };
    for index in 0..count {
        if let Err(error) = command(index, &before.sources_sha256) {
            let unwritten = write(root, &receipt(Outcome::Fail, index + 1)).err();
            return Err(RunFault::Command {
                index,
                error,
                unwritten,
            });
        }
    }
    if inputs(root, suite).map_err(RunFault::Checkout)? != before {
        return Err(RunFault::Changed);
    }
    let passed = receipt(Outcome::Pass, count);
    write(root, &passed).map_err(RunFault::Write)?;
    Ok(passed)
}

/// Why a container refuses to run a command of a suite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewFault {
    /// The checkout of the container gave no digest.
    Checkout(CheckoutFault),
    /// The covered files that the container reads differ from the ones that the host hashed.
    Covered { host: String, container: String },
}

impl fmt::Display for ViewFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Checkout(fault) => write!(formatter, "{fault}"),
            Self::Covered { host, container } => write!(
                formatter,
                "the container reads covered files with digest {container}, and the host hashed {host}"
            ),
        }
    }
}

/// Compares the covered files that a container reads with the digest that the host computed before the run.
///
/// A mount can show a container an older copy of a file for a short time after an edit, and the tools would then run on other bytes than the receipt names.
///
/// # Errors
///
/// Returns an unreadable checkout and a digest that differs from the one of the host.
pub fn compare(root: &Path, suite: Suite, host: &str) -> Result<(), ViewFault> {
    let container = inputs(root, suite)
        .map_err(ViewFault::Checkout)?
        .sources_sha256;
    if container == host {
        Ok(())
    } else {
        Err(ViewFault::Covered {
            host: host.to_owned(),
            container,
        })
    }
}

fn write(root: &Path, receipt: &Receipt) -> Result<(), CheckoutFault> {
    fs::create_dir_all(root.join(RECEIPTS)).map_err(|error| fault(RECEIPTS, error))?;
    let path = receipt_path(receipt.suite);
    fs::write(root.join(&path), receipt.text()).map_err(|error| fault(&path, error))
}

use sha2::{Digest, Sha256};
use std::{
    env, fmt, fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};
use xtask::{
    decisions,
    firmware::Selection,
    sources::{Inventory, ObservedFile, PRESERVED_DIRECTORY},
    vendor::{Content, Entry, RECORD_FILE, Record, check_tree},
};

mod dependencies;
mod device;

const COMMANDS: &str = "check, docs, dependencies, sources fetch, firmware [all|radio-a|radio-b|idf61], firmware-clippy [all|radio-a|radio-b|idf61], firmware-probe";
const REFERENCES: &str = ".agents/skills/waveshare-esp32-p4-knob/references";
const DECISIONS: &str = "docs/adr";
const VENDORED: &str = "vendor";
const REQUIRED_DOCUMENTS: [&str; 9] = [
    "AGENTS.md",
    "NOTICE",
    ".agents/skills/waveshare-esp32-p4-knob/SKILL.md",
    ".agents/skills/waveshare-esp32-p4-knob/references/hardware.md",
    ".agents/skills/waveshare-esp32-p4-knob/references/interaction.md",
    ".agents/skills/waveshare-esp32-p4-knob/references/development.md",
    ".agents/skills/waveshare-esp32-p4-knob/references/verification.md",
    ".agents/skills/waveshare-esp32-p4-knob/references/source-catalog.md",
    "docs/acceptance/device-measurements.toml",
];

#[derive(Debug)]
struct TaskError(String);

impl fmt::Display for TaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for TaskError {}

fn at(path: &Path, error: impl fmt::Display) -> TaskError {
    TaskError(format!("{}: {error}", path.display()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Task {
    Check,
    Docs,
    Dependencies,
    FetchSources,
    Firmware(Selection),
    FirmwareClippy(Selection),
    FirmwareProbe,
}

fn parse(arguments: &[String]) -> Result<Task, TaskError> {
    let mut arguments = arguments.iter().map(String::as_str);
    let task = match arguments.next() {
        None => {
            return Err(TaskError(format!(
                "missing command; expected one of: {COMMANDS}"
            )));
        }
        Some("check") => Task::Check,
        Some("docs") => Task::Docs,
        Some("dependencies") => Task::Dependencies,
        Some(command @ ("firmware" | "firmware-clippy")) => {
            let selection = match arguments.next() {
                None => Selection::All,
                Some(name) => Selection::parse(name).ok_or_else(|| {
                    TaskError(format!(
                        "unknown firmware variant: {name}; expected one of: {COMMANDS}"
                    ))
                })?,
            };
            if command == "firmware" {
                Task::Firmware(selection)
            } else {
                Task::FirmwareClippy(selection)
            }
        }
        Some("firmware-probe") => Task::FirmwareProbe,
        Some("sources") => match arguments.next() {
            Some("fetch") => Task::FetchSources,
            Some(other) => {
                return Err(TaskError(format!(
                    "unknown command: sources {other}; expected one of: {COMMANDS}"
                )));
            }
            None => {
                return Err(TaskError(format!(
                    "missing command after sources; expected one of: {COMMANDS}"
                )));
            }
        },
        Some(other) => {
            return Err(TaskError(format!(
                "unknown command: {other}; expected one of: {COMMANDS}"
            )));
        }
    };
    match arguments.next() {
        Some(surplus) => Err(TaskError(format!("unexpected argument: {surplus}"))),
        None => Ok(task),
    }
}

fn run(program: &str, arguments: &[&str]) -> Result<(), TaskError> {
    println!("phase=command program={program} args={arguments:?}");
    let status = Command::new(program)
        .args(arguments)
        .status()
        .map_err(|error| TaskError(format!("{program}: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(TaskError(format!(
            "{program} {} failed: {status}",
            arguments.join(" ")
        )))
    }
}

fn digest(path: &Path) -> Result<String, TaskError> {
    let bytes = fs::read(path).map_err(|error| at(path, error))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn observe(
    directory: &Path,
    relative: &str,
    files: &mut Vec<ObservedFile>,
) -> Result<(), TaskError> {
    let mut entries = fs::read_dir(directory)
        .map_err(|error| at(directory, error))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| at(directory, error))?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let name = entry.file_name();
        let name = name
            .to_str()
            .ok_or_else(|| at(&path, "file name is not UTF-8"))?;
        let local_file = format!("{relative}/{name}");
        let kind = entry.file_type().map_err(|error| at(&path, error))?;
        if kind.is_dir() {
            observe(&path, &local_file, files)?;
        } else if kind.is_file() {
            files.push(ObservedFile {
                local_file,
                sha256: digest(&path)?,
            });
        } else {
            return Err(at(&path, "preserved sources hold regular files only"));
        }
    }
    Ok(())
}

fn preserved(references: &Path) -> Result<Vec<ObservedFile>, TaskError> {
    let directory = references.join(PRESERVED_DIRECTORY);
    let mut files = Vec::new();
    if directory.is_dir() {
        observe(&directory, PRESERVED_DIRECTORY, &mut files)?;
    }
    Ok(files)
}

fn inventory(references: &Path) -> Result<Inventory, TaskError> {
    let path = references.join("sources.toml");
    let text = fs::read_to_string(&path).map_err(|error| at(&path, error))?;
    Inventory::parse(&text).map_err(|fault| at(&path, fault))
}

fn docs() -> Result<(), TaskError> {
    for document in REQUIRED_DOCUMENTS {
        let path = Path::new(document);
        let length = fs::metadata(path).map_err(|error| at(path, error))?.len();
        if length == 0 {
            return Err(at(path, "development reference is empty"));
        }
    }
    let references = Path::new(REFERENCES);
    let inventory = inventory(references)?;
    inventory
        .check_preserved(&preserved(references)?)
        .map_err(|fault| at(references, fault))?;
    let directory = Path::new(DECISIONS);
    let mut records: Vec<PathBuf> = fs::read_dir(directory)
        .map_err(|error| at(directory, error))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()
        .map_err(|error| at(directory, error))?;
    records.retain(|path| path.extension().is_some_and(|extension| extension == "md"));
    records.sort();
    if records.is_empty() {
        return Err(at(directory, "no decision record"));
    }
    for record in &records {
        let text = fs::read_to_string(record).map_err(|error| at(record, error))?;
        decisions::check(&text).map_err(|fault| at(record, fault))?;
    }
    let vendored = vendored()?;
    println!(
        "Development references, {} sources, {} decision records, and {vendored} vendored trees passed",
        inventory.sources().len(),
        records.len()
    );
    Ok(())
}

fn archive_entries(path: &Path) -> Result<Vec<Entry>, TaskError> {
    let file = fs::File::open(path).map_err(|error| at(path, error))?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    let mut entries = Vec::new();
    for entry in archive.entries().map_err(|error| at(path, error))? {
        let mut entry = entry.map_err(|error| at(path, error))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let relative: PathBuf = entry
            .path()
            .map_err(|error| at(path, error))?
            .components()
            .skip(1)
            .collect();
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|error| at(path, error))?;
        entries.push(Entry {
            path: relative
                .to_str()
                .ok_or_else(|| at(path, "archive path is not UTF-8"))?
                .to_owned(),
            sha256: format!("{:x}", Sha256::digest(bytes)),
        });
    }
    Ok(entries)
}

fn vendored() -> Result<usize, TaskError> {
    let root = Path::new(VENDORED);
    let mut trees: Vec<PathBuf> = fs::read_dir(root)
        .map_err(|error| at(root, error))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()
        .map_err(|error| at(root, error))?;
    trees.retain(|path| path.is_dir());
    trees.sort();
    for tree in &trees {
        let record_path = tree.join(RECORD_FILE);
        let text = fs::read_to_string(&record_path).map_err(|error| at(&record_path, error))?;
        let record = Record::parse(&text).map_err(|fault| at(&record_path, fault))?;
        let (upstream, archive) = match record.content() {
            Content::Archive { file, sha256 } => {
                let archive = tree.join(file);
                if digest(&archive)? != *sha256 {
                    return Err(at(&archive, "archive differs from its recorded sha256"));
                }
                (archive_entries(&archive)?, Some(file.as_str()))
            }
            Content::Files(files) => (files.clone(), None),
        };
        let mut observed = Vec::new();
        observe(tree, ".", &mut observed)?;
        let files: Vec<Entry> = observed
            .into_iter()
            .filter_map(|file| {
                let path = file.local_file.strip_prefix("./")?;
                (path != RECORD_FILE && Some(path) != archive).then(|| Entry {
                    path: path.to_owned(),
                    sha256: file.sha256,
                })
            })
            .collect();
        check_tree(record.modified_files(), &upstream, &files).map_err(|fault| at(tree, fault))?;
    }
    Ok(trees.len())
}

fn fetch_sources() -> Result<(), TaskError> {
    let references = Path::new(REFERENCES);
    let inventory = inventory(references)?;
    let observed = preserved(references)?;
    let mut retrieved = 0_usize;
    for source in inventory.retrievals(&observed) {
        let Some(file) = source.preserved() else {
            continue;
        };
        let destination = references.join(file.local_file());
        let parent = destination
            .parent()
            .ok_or_else(|| at(&destination, "preserved path has no directory"))?;
        fs::create_dir_all(parent).map_err(|error| at(parent, error))?;
        let name = destination
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| at(&destination, "preserved path has no UTF-8 file name"))?;
        let partial = destination.with_file_name(format!("{name}.partial"));
        let target = partial
            .to_str()
            .ok_or_else(|| at(&partial, "path is not UTF-8"))?;
        run(
            "curl",
            &[
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--proto",
                "=https",
                "--output",
                target,
                source.url(),
            ],
        )?;
        let actual = digest(&partial)?;
        if actual != file.sha256() {
            fs::remove_file(&partial).map_err(|error| at(&partial, error))?;
            return Err(at(
                &destination,
                format!("retrieved bytes have sha256 {actual}, which differs from the record"),
            ));
        }
        fs::rename(&partial, &destination).map_err(|error| at(&destination, error))?;
        retrieved += 1;
    }
    println!("Retrieved {retrieved} preserved sources");
    Ok(())
}

fn check() -> Result<(), TaskError> {
    run("cargo", &["fmt", "--all", "--check"])?;
    run(
        "cargo",
        &[
            "clippy",
            "--locked",
            "--workspace",
            "--all-targets",
            "--all-features",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run(
        "cargo",
        &["test", "--locked", "--workspace", "--all-features"],
    )?;
    docs()?;
    run("actionlint", &[])?;
    run(
        "zizmor",
        &[
            "--offline",
            "--persona",
            "pedantic",
            "--strict-collection",
            "--no-config",
            ".github/workflows",
        ],
    )
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let outcome = parse(&arguments).and_then(|task| match task {
        Task::Check => check(),
        Task::Docs => docs(),
        Task::Dependencies => dependencies::check(),
        Task::FetchSources => fetch_sources(),
        Task::Firmware(selection) => device::build(selection),
        Task::FirmwareClippy(selection) => device::lint(selection),
        Task::FirmwareProbe => device::probe(),
    });
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

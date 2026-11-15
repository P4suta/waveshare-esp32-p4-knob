use std::{collections::BTreeSet, fmt};

pub const REQUIRED_FIELDS: [&str; 6] = [
    "url",
    "retrieved",
    "model",
    "revision",
    "license",
    "unverified",
];
/// The fields of a record in the inventory of fonts and icons.
pub const ASSET_FIELDS: [&str; 5] = ["url", "retrieved", "revision", "license", "role"];
pub const PRESERVED_DIRECTORY: &str = "upstream";
const SHA256_HEX_DIGITS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preserved {
    local_file: String,
    sha256: String,
}

impl Preserved {
    pub fn local_file(&self) -> &str {
        &self.local_file
    }

    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    url: String,
    preserved: Option<Preserved>,
}

impl Source {
    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn preserved(&self) -> Option<&Preserved> {
        self.preserved.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedFile {
    pub local_file: String,
    pub sha256: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum InventoryFault {
    Syntax(String),
    NoSources,
    MissingField { record: usize, field: &'static str },
    FileWithoutDigest { record: usize },
    DigestWithoutFile { record: usize },
    MalformedDigest { record: usize },
    PathOutsidePreservedDirectory { record: usize },
    DuplicateFile { record: usize },
}

impl fmt::Display for InventoryFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(detail) => {
                write!(formatter, "source inventory is not valid TOML: {detail}")
            }
            Self::NoSources => formatter.write_str("source inventory lists no [[source]] record"),
            Self::MissingField { record, field } => {
                write!(formatter, "source record {record} is missing {field}")
            }
            Self::FileWithoutDigest { record } => {
                write!(
                    formatter,
                    "source record {record} names local_file without sha256"
                )
            }
            Self::DigestWithoutFile { record } => {
                write!(
                    formatter,
                    "source record {record} names sha256 without local_file"
                )
            }
            Self::MalformedDigest { record } => write!(
                formatter,
                "source record {record} needs a sha256 of {SHA256_HEX_DIGITS} lowercase hexadecimal digits"
            ),
            Self::PathOutsidePreservedDirectory { record } => write!(
                formatter,
                "source record {record} needs a local_file below {PRESERVED_DIRECTORY}/ without traversal"
            ),
            Self::DuplicateFile { record } => {
                write!(
                    formatter,
                    "source record {record} repeats an earlier local_file"
                )
            }
        }
    }
}

impl std::error::Error for InventoryFault {}

#[derive(Debug, PartialEq, Eq)]
pub enum PreservationFault {
    Missing { local_file: String },
    DigestMismatch { local_file: String, actual: String },
    Unlisted { local_file: String },
}

impl fmt::Display for PreservationFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { local_file } => {
                write!(formatter, "preserved source is missing: {local_file}")
            }
            Self::DigestMismatch { local_file, actual } => write!(
                formatter,
                "preserved source {local_file} has sha256 {actual}, which differs from its record"
            ),
            Self::Unlisted { local_file } => {
                write!(
                    formatter,
                    "preserved file has no source record: {local_file}"
                )
            }
        }
    }
}

impl std::error::Error for PreservationFault {}

#[derive(Debug, PartialEq, Eq)]
pub struct Inventory {
    sources: Vec<Source>,
}

impl Inventory {
    /// Reads the inventory of fonts and icons.
    pub fn parse_assets(text: &str) -> Result<Self, InventoryFault> {
        Self::parse_records(text, &ASSET_FIELDS)
    }

    /// Reads the inventory of hardware sources.
    pub fn parse(text: &str) -> Result<Self, InventoryFault> {
        Self::parse_records(text, &REQUIRED_FIELDS)
    }

    fn parse_records(text: &str, required: &[&'static str]) -> Result<Self, InventoryFault> {
        let table = text
            .parse::<toml::Table>()
            .map_err(|error| InventoryFault::Syntax(error.to_string()))?;
        let records = table
            .get("source")
            .and_then(toml::Value::as_array)
            .filter(|records| !records.is_empty())
            .ok_or(InventoryFault::NoSources)?;
        let mut sources = Vec::with_capacity(records.len());
        let mut files = BTreeSet::new();
        for (record, value) in records.iter().enumerate() {
            for field in required {
                if text_field(value, field).is_none() {
                    return Err(InventoryFault::MissingField { record, field });
                }
            }
            let url = text_field(value, "url").ok_or(InventoryFault::MissingField {
                record,
                field: "url",
            })?;
            let preserved = match (value.get("local_file"), value.get("sha256")) {
                (None, None) => None,
                (Some(_), None) => return Err(InventoryFault::FileWithoutDigest { record }),
                (None, Some(_)) => return Err(InventoryFault::DigestWithoutFile { record }),
                (Some(file), Some(digest)) => {
                    let local_file = file
                        .as_str()
                        .filter(|path| inside_preserved_directory(path))
                        .ok_or(InventoryFault::PathOutsidePreservedDirectory { record })?;
                    let sha256 = digest
                        .as_str()
                        .filter(|digest| is_sha256(digest))
                        .ok_or(InventoryFault::MalformedDigest { record })?;
                    if !files.insert(local_file) {
                        return Err(InventoryFault::DuplicateFile { record });
                    }
                    Some(Preserved {
                        local_file: local_file.to_owned(),
                        sha256: sha256.to_owned(),
                    })
                }
            };
            sources.push(Source {
                url: url.to_owned(),
                preserved,
            });
        }
        Ok(Self { sources })
    }

    pub fn sources(&self) -> &[Source] {
        &self.sources
    }

    pub fn check_preserved(&self, observed: &[ObservedFile]) -> Result<(), PreservationFault> {
        for expected in self.sources.iter().filter_map(Source::preserved) {
            let found = observed
                .iter()
                .find(|file| file.local_file == expected.local_file)
                .ok_or_else(|| PreservationFault::Missing {
                    local_file: expected.local_file.clone(),
                })?;
            if found.sha256 != expected.sha256 {
                return Err(PreservationFault::DigestMismatch {
                    local_file: expected.local_file.clone(),
                    actual: found.sha256.clone(),
                });
            }
        }
        match observed.iter().find(|file| !self.lists(&file.local_file)) {
            Some(file) => Err(PreservationFault::Unlisted {
                local_file: file.local_file.clone(),
            }),
            None => Ok(()),
        }
    }

    pub fn retrievals<'a>(
        &'a self,
        observed: &'a [ObservedFile],
    ) -> impl Iterator<Item = &'a Source> + 'a {
        self.sources.iter().filter(move |source| {
            source.preserved().is_some_and(|expected| {
                !observed.iter().any(|file| {
                    file.local_file == expected.local_file && file.sha256 == expected.sha256
                })
            })
        })
    }

    fn lists(&self, local_file: &str) -> bool {
        self.sources
            .iter()
            .filter_map(Source::preserved)
            .any(|expected| expected.local_file == local_file)
    }
}

fn text_field<'a>(record: &'a toml::Value, field: &str) -> Option<&'a str> {
    record
        .get(field)
        .and_then(toml::Value::as_str)
        .filter(|text| !text.is_empty())
}

fn is_sha256(digest: &str) -> bool {
    digest.len() == SHA256_HEX_DIGITS
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn inside_preserved_directory(path: &str) -> bool {
    let mut components = path.split('/');
    components.next() == Some(PRESERVED_DIRECTORY)
        && !path.contains('\\')
        && components.clone().next().is_some()
        && components.all(|component| !matches!(component, "" | "." | ".."))
}

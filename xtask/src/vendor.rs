use std::fmt;

pub const RECORD_FILE: &str = "UPSTREAM.toml";
const REQUIRED_FIELDS: [&str; 7] = [
    "name",
    "version",
    "source",
    "commit",
    "retrieved",
    "license",
    "change",
];
const SHA256_HEX_DIGITS: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Archive { file: String, sha256: String },
    Files(Vec<Entry>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum RecordFault {
    Syntax(String),
    MissingField(&'static str),
    NoUpstreamContent,
    AmbiguousUpstreamContent,
    MalformedDigest,
}

impl fmt::Display for RecordFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(detail) => write!(formatter, "record is not valid TOML: {detail}"),
            Self::MissingField(field) => write!(formatter, "record is missing {field}"),
            Self::NoUpstreamContent => {
                formatter.write_str("record names neither an archive nor file digests")
            }
            Self::AmbiguousUpstreamContent => {
                formatter.write_str("record names both an archive and file digests")
            }
            Self::MalformedDigest => write!(
                formatter,
                "record needs sha256 values of {SHA256_HEX_DIGITS} lowercase hexadecimal digits"
            ),
        }
    }
}

impl std::error::Error for RecordFault {}

#[derive(Debug, PartialEq, Eq)]
pub enum TreeFault {
    Missing { path: String },
    Altered { path: String },
    UnchangedModification { path: String },
    UnknownModification { path: String },
    Unlisted { path: String },
}

impl fmt::Display for TreeFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { path } => write!(formatter, "upstream file is missing: {path}"),
            Self::Altered { path } => write!(
                formatter,
                "{path} differs from upstream without a modified_files entry"
            ),
            Self::UnchangedModification { path } => write!(
                formatter,
                "{path} equals upstream although modified_files lists it"
            ),
            Self::UnknownModification { path } => write!(
                formatter,
                "modified_files lists {path}, which upstream doesn't carry"
            ),
            Self::Unlisted { path } => write!(formatter, "{path} has no upstream counterpart"),
        }
    }
}

impl std::error::Error for TreeFault {}

#[derive(Debug, PartialEq, Eq)]
pub struct Record {
    name: String,
    modified_files: Vec<String>,
    content: Content,
}

impl Record {
    pub fn parse(text: &str) -> Result<Self, RecordFault> {
        let table = text
            .parse::<toml::Table>()
            .map_err(|error| RecordFault::Syntax(error.to_string()))?;
        for field in REQUIRED_FIELDS {
            if string(&table, field).is_none() {
                return Err(RecordFault::MissingField(field));
            }
        }
        let name = string(&table, "name").ok_or(RecordFault::MissingField("name"))?;
        let modified_files = table
            .get("modified_files")
            .and_then(toml::Value::as_array)
            .and_then(|files| {
                files
                    .iter()
                    .map(|file| file.as_str().map(str::to_owned))
                    .collect::<Option<Vec<_>>>()
            })
            .ok_or(RecordFault::MissingField("modified_files"))?;
        let files = table.get("file").and_then(toml::Value::as_array);
        let content = match (string(&table, "archive"), files) {
            (None, None) => return Err(RecordFault::NoUpstreamContent),
            (Some(_), Some(_)) => return Err(RecordFault::AmbiguousUpstreamContent),
            (Some(file), None) => Content::Archive {
                file: file.to_owned(),
                sha256: digest(table.get("sha256"))?,
            },
            (None, Some(files)) => Content::Files(
                files
                    .iter()
                    .map(|file| {
                        Ok(Entry {
                            path: file
                                .get("path")
                                .and_then(toml::Value::as_str)
                                .filter(|path| !path.is_empty())
                                .ok_or(RecordFault::MissingField("path"))?
                                .to_owned(),
                            sha256: digest(file.get("sha256"))?,
                        })
                    })
                    .collect::<Result<_, RecordFault>>()?,
            ),
        };
        Ok(Self {
            name: name.to_owned(),
            modified_files,
            content,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn modified_files(&self) -> &[String] {
        &self.modified_files
    }

    pub fn content(&self) -> &Content {
        &self.content
    }
}

fn string<'a>(table: &'a toml::Table, field: &str) -> Option<&'a str> {
    table
        .get(field)
        .and_then(toml::Value::as_str)
        .filter(|text| !text.is_empty())
}

fn digest(value: Option<&toml::Value>) -> Result<String, RecordFault> {
    value
        .and_then(toml::Value::as_str)
        .filter(|digest| {
            digest.len() == SHA256_HEX_DIGITS
                && digest
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
        .map(str::to_owned)
        .ok_or(RecordFault::MalformedDigest)
}

pub fn check_tree(
    modified_files: &[String],
    upstream: &[Entry],
    tree: &[Entry],
) -> Result<(), TreeFault> {
    if let Some(path) = modified_files
        .iter()
        .find(|path| !upstream.iter().any(|entry| entry.path == **path))
    {
        return Err(TreeFault::UnknownModification { path: path.clone() });
    }
    for expected in upstream {
        let path = || expected.path.clone();
        let found = tree
            .iter()
            .find(|entry| entry.path == expected.path)
            .ok_or_else(|| TreeFault::Missing { path: path() })?;
        let listed = modified_files.contains(&expected.path);
        let equal = found.sha256 == expected.sha256;
        if listed && equal {
            return Err(TreeFault::UnchangedModification { path: path() });
        }
        if !listed && !equal {
            return Err(TreeFault::Altered { path: path() });
        }
    }
    match tree
        .iter()
        .find(|entry| !upstream.iter().any(|expected| expected.path == entry.path))
    {
        Some(entry) => Err(TreeFault::Unlisted {
            path: entry.path.clone(),
        }),
        None => Ok(()),
    }
}

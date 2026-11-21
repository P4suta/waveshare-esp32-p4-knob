//! The lint rules of the root configuration that the lint configuration of the firmware has to keep.
//!
//! Clippy reads the nearest configuration of a crate alone, so the firmware workspace copies every rule of the root configuration.

use std::fmt;

/// The tables whose rules the firmware configuration keeps.
const TABLES: [&str; 2] = ["disallowed-types", "disallowed-methods"];

/// Why the gate can't compare the configurations.
#[derive(Debug, PartialEq, Eq)]
pub enum LintFault {
    /// A configuration isn't valid TOML, with the name of the configuration.
    Syntax(&'static str),
}

impl fmt::Display for LintFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(name) => write!(formatter, "the {name} lint configuration isn't TOML"),
        }
    }
}

/// The rules of the root configuration that the firmware configuration lacks.
///
/// Each rule names its table and its path.
///
/// # Errors
///
/// Returns [`LintFault::Syntax`] when a configuration isn't TOML.
pub fn missing(root: &str, firmware: &str) -> Result<Vec<String>, LintFault> {
    let root = root
        .parse::<toml::Table>()
        .map_err(|_| LintFault::Syntax("root"))?;
    let firmware = firmware
        .parse::<toml::Table>()
        .map_err(|_| LintFault::Syntax("firmware"))?;
    let mut absent = Vec::new();
    for table in TABLES {
        let kept = paths(&firmware, table);
        for path in paths(&root, table) {
            if !kept.contains(&path) {
                absent.push(format!("{table} {path}"));
            }
        }
    }
    Ok(absent)
}

/// The paths of the rules of one table, in the order of the configuration.
///
/// Clippy takes a rule as a bare path or as a table with a `path` key.
fn paths<'a>(configuration: &'a toml::Table, table: &str) -> Vec<&'a str> {
    configuration
        .get(table)
        .and_then(toml::Value::as_array)
        .map(|rules| {
            rules
                .iter()
                .filter_map(|rule| {
                    rule.as_str()
                        .or_else(|| rule.get("path").and_then(toml::Value::as_str))
                })
                .collect()
        })
        .unwrap_or_default()
}

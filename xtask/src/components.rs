//! Judges the output of a case program that runs a C component of the firmware on the host.

use std::fmt;

/// Why the output of a case program shows no complete run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaseFault {
    /// The program printed no case.
    NoCases,
    /// The program printed a case twice.
    Repeated(String),
    /// The program printed a line that names no passed case.
    Unexpected(String),
}

impl fmt::Display for CaseFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCases => formatter.write_str("the case program ran no case"),
            Self::Repeated(name) => write!(formatter, "the case program ran {name} twice"),
            Self::Unexpected(line) => write!(formatter, "unexpected line {line:?}"),
        }
    }
}

impl std::error::Error for CaseFault {}

/// Counts the passed cases in the output of a case program.
///
/// # Errors
///
/// Returns a fault for an output without cases, a repeated case, and a line that names no passed case.
pub fn passed_cases(printed: &str) -> Result<usize, CaseFault> {
    let mut names: Vec<&str> = Vec::new();
    for line in printed.lines().filter(|line| !line.trim().is_empty()) {
        let name = line
            .strip_prefix("case ")
            .and_then(|rest| rest.strip_suffix(" passed"))
            .filter(|name| !name.is_empty() && !name.contains(char::is_whitespace))
            .ok_or_else(|| CaseFault::Unexpected(line.to_owned()))?;
        if names.contains(&name) {
            return Err(CaseFault::Repeated(name.to_owned()));
        }
        names.push(name);
    }
    if names.is_empty() {
        Err(CaseFault::NoCases)
    } else {
        Ok(names.len())
    }
}

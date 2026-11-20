//! The comparison of a retrieved file with the digest of its record.

use sha2::{Digest, Sha256};
use std::{fmt, fs, path::Path};

/// Why a retrieved file reached no destination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettleFault {
    /// A read, a move, or a removal of the retrieved file failed, with the words of the error.
    File(String),
    /// The retrieved bytes have another SHA-256 than the record.
    Mismatch { actual: String },
}

impl fmt::Display for SettleFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(error) => formatter.write_str(error),
            Self::Mismatch { actual } => write!(
                formatter,
                "retrieved bytes have sha256 {actual}, which differs from the record"
            ),
        }
    }
}

impl std::error::Error for SettleFault {}

/// Moves a retrieved file to its destination when its SHA-256 equals the recorded one, and removes it otherwise.
///
/// # Errors
///
/// Returns the digest of a file that differs from the record, or the error of a file operation.
pub fn settle(partial: &Path, destination: &Path, sha256: &str) -> Result<(), SettleFault> {
    let failed =
        |error: std::io::Error| SettleFault::File(format!("{}: {error}", partial.display()));
    let bytes = fs::read(partial).map_err(failed)?;
    let actual = format!("{:x}", Sha256::digest(bytes));
    if actual != sha256 {
        fs::remove_file(partial).map_err(failed)?;
        return Err(SettleFault::Mismatch { actual });
    }
    fs::rename(partial, destination).map_err(failed)
}

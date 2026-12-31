use std::error::Error;
use std::fmt;
use std::io;

#[derive(Debug)]
pub enum WalError {
    Io(io::Error),
    InUse,
    Corrupted { line: usize },
}

impl From<io::Error> for WalError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for WalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "cannot access the WAL: {error}"),
            Self::InUse => write!(f, "the data directory is in use by another process"),
            Self::Corrupted { line } => write!(f, "the WAL is corrupted at line {line}"),
        }
    }
}

impl Error for WalError {}

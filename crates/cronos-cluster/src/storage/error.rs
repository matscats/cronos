use std::error::Error;
use std::fmt;

use cronos_wal::WalError;

#[derive(Debug)]
pub enum StorageError {
    Wal(WalError),
    InvalidRecord { line: usize, message: String },
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wal(error) => write!(f, "{error}"),
            Self::InvalidRecord { line, message } => {
                write!(f, "line {line} is not a valid Raft record: {message}")
            }
        }
    }
}

impl Error for StorageError {}

impl From<WalError> for StorageError {
    fn from(error: WalError) -> Self {
        Self::Wal(error)
    }
}

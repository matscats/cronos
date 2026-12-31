use std::error::Error;
use std::fmt;

use crate::wal::WalError;

#[derive(Debug)]
pub enum LaunchLogError {
    Wal(WalError),
    InvalidEvent { line: usize, message: String },
}

impl From<WalError> for LaunchLogError {
    fn from(error: WalError) -> Self {
        Self::Wal(error)
    }
}

impl fmt::Display for LaunchLogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wal(error) => write!(f, "{error}"),
            Self::InvalidEvent { line, message } => {
                write!(f, "the WAL has an invalid event at line {line}: {message}")
            }
        }
    }
}

impl Error for LaunchLogError {}

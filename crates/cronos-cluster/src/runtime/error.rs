use std::error::Error;
use std::fmt;

use crate::storage::StorageError;

#[derive(Debug)]
pub enum ClusterError {
    Storage(StorageError),
    CommandTooLarge { size: usize, limit: usize },
    Stopped,
}

impl fmt::Display for ClusterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage(error) => write!(f, "{error}"),
            Self::CommandTooLarge { size, limit } => {
                write!(f, "the command has {size} bytes, but the limit is {limit}")
            }
            Self::Stopped => write!(f, "this node has stopped"),
        }
    }
}

impl Error for ClusterError {}

impl From<StorageError> for ClusterError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

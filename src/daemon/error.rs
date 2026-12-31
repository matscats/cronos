use std::error::Error;
use std::fmt;

use tokio::task::JoinError;

#[derive(Debug)]
pub enum DaemonError {
    NothingToRun,
    LaunchTask(JoinError),
}

impl From<JoinError> for DaemonError {
    fn from(error: JoinError) -> Self {
        Self::LaunchTask(error)
    }
}

impl fmt::Display for DaemonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NothingToRun => write!(f, "no job will ever run"),
            Self::LaunchTask(error) => write!(f, "a launch task failed: {error}"),
        }
    }
}

impl Error for DaemonError {}

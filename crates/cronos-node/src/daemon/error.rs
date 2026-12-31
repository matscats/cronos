use std::error::Error;
use std::fmt;

use tokio::task::JoinError;

use crate::launch_log::LaunchLogError;

#[derive(Debug)]
pub enum DaemonError {
    NothingToRun,
    LaunchTask(JoinError),
    LaunchLog(LaunchLogError),
}

impl From<JoinError> for DaemonError {
    fn from(error: JoinError) -> Self {
        Self::LaunchTask(error)
    }
}

impl From<LaunchLogError> for DaemonError {
    fn from(error: LaunchLogError) -> Self {
        Self::LaunchLog(error)
    }
}

impl fmt::Display for DaemonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NothingToRun => write!(f, "no job will ever run"),
            Self::LaunchTask(error) => write!(f, "a launch task failed: {error}"),
            Self::LaunchLog(error) => write!(f, "{error}"),
        }
    }
}

impl Error for DaemonError {}

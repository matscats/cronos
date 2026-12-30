use std::error::Error;
use std::fmt;

use crate::cron::CronError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobsError {
    InvalidFormat(String),
    InvalidJob { name: String, reason: JobError },
    DuplicateName(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobError {
    EmptyName,
    EmptyCommand,
    InvalidSchedule(CronError),
}

impl From<CronError> for JobError {
    fn from(error: CronError) -> Self {
        Self::InvalidSchedule(error)
    }
}

impl fmt::Display for JobsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormat(message) => write!(f, "invalid jobs file: {message}"),
            Self::InvalidJob { name, reason } => write!(f, "invalid job '{name}': {reason}"),
            Self::DuplicateName(name) => write!(f, "job '{name}' is defined more than once"),
        }
    }
}

impl fmt::Display for JobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "name is empty"),
            Self::EmptyCommand => write!(f, "command is empty"),
            Self::InvalidSchedule(error) => write!(f, "{error}"),
        }
    }
}

impl Error for JobsError {}
impl Error for JobError {}

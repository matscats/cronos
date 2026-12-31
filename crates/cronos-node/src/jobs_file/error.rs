use std::error::Error;
use std::fmt;

use cronos_scheduling::job::JobsError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobsFileError {
    CannotRead { path: String, message: String },
    InvalidFormat(String),
    InvalidJobs(JobsError),
}

impl From<JobsError> for JobsFileError {
    fn from(error: JobsError) -> Self {
        Self::InvalidJobs(error)
    }
}

impl fmt::Display for JobsFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CannotRead { path, message } => write!(f, "cannot read {path}: {message}"),
            Self::InvalidFormat(message) => write!(f, "invalid jobs file: {message}"),
            Self::InvalidJobs(error) => write!(f, "{error}"),
        }
    }
}

impl Error for JobsFileError {}

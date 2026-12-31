use std::fs;

use super::{JobsFileError, JobsParser};
use cronos_scheduling::job::Jobs;

pub fn load_jobs(path: &str, parser: &impl JobsParser) -> Result<Jobs, JobsFileError> {
    let text = fs::read_to_string(path).map_err(|error| JobsFileError::CannotRead {
        path: path.to_string(),
        message: error.to_string(),
    })?;

    parser.parse(&text)
}

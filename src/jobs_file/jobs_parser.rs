use super::JobsFileError;
use crate::job::Jobs;

pub trait JobsParser {
    fn parse(&self, text: &str) -> Result<Jobs, JobsFileError>;
}

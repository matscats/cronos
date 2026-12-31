use super::JobsFileError;
use cronos_scheduling::job::Jobs;

pub trait JobsParser {
    fn parse(&self, text: &str) -> Result<Jobs, JobsFileError>;
}

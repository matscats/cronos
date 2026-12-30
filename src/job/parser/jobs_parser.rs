use crate::job::{Jobs, JobsError};

pub trait JobsParser {
    fn parse(&self, text: &str) -> Result<Jobs, JobsError>;
}

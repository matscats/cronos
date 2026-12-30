mod error;
#[allow(clippy::module_inception)]
mod job;
mod jobs;
mod parser;

pub use error::{JobError, JobsError};
pub use job::Job;
pub use jobs::Jobs;
pub use parser::{JobsParser, TomlParser};

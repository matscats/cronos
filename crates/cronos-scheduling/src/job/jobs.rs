use std::collections::HashSet;

use super::{Job, JobsError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jobs {
    jobs: Vec<Job>,
}

impl Jobs {
    pub fn new(jobs: Vec<Job>) -> Result<Self, JobsError> {
        let mut seen = HashSet::new();

        if let Some(job) = jobs.iter().find(|job| !seen.insert(job.name())) {
            return Err(JobsError::DuplicateName(job.name().to_string()));
        }

        Ok(Self { jobs })
    }

    pub fn iter(&self) -> impl Iterator<Item = &Job> {
        self.jobs.iter()
    }
}

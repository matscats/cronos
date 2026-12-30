use super::JobError;
use crate::cron::CronExpression;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    name: String,
    schedule: CronExpression,
    program: String,
    args: Vec<String>,
}

impl Job {
    pub fn new(
        name: String,
        schedule: CronExpression,
        command: Vec<String>,
    ) -> Result<Self, JobError> {
        if name.trim().is_empty() {
            return Err(JobError::EmptyName);
        }

        let mut command = command.into_iter();
        let Some(program) = command.next().filter(|program| !program.is_empty()) else {
            return Err(JobError::EmptyCommand);
        };

        Ok(Self {
            name,
            schedule,
            program,
            args: command.collect(),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn schedule(&self) -> &CronExpression {
        &self.schedule
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn args(&self) -> &[String] {
        &self.args
    }
}

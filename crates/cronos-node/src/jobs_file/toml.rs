use serde::Deserialize;

use super::{JobsFileError, JobsParser};
use cronos_scheduling::job::{Job, JobError, Jobs, JobsError};

pub struct TomlParser;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawJobs {
    jobs: Vec<RawJob>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawJob {
    name: String,
    schedule: String,
    command: Vec<String>,
}

impl RawJob {
    fn into_job(self) -> Result<Job, JobsError> {
        let name = self.name.clone();
        Job::try_from(self).map_err(|reason| JobsError::InvalidJob { name, reason })
    }
}

impl JobsParser for TomlParser {
    fn parse(&self, text: &str) -> Result<Jobs, JobsFileError> {
        let raw: RawJobs = toml::from_str(text).map_err(|error| {
            JobsFileError::InvalidFormat(error.to_string().trim_end().to_string())
        })?;

        let jobs: Vec<Job> = raw
            .jobs
            .into_iter()
            .map(RawJob::into_job)
            .collect::<Result<_, _>>()?;

        Ok(Jobs::new(jobs)?)
    }
}

impl TryFrom<RawJob> for Job {
    type Error = JobError;

    fn try_from(raw: RawJob) -> Result<Self, Self::Error> {
        Self::new(raw.name, raw.schedule.parse()?, raw.command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(name: &str, schedule: &str, command: &str) -> String {
        format!("[[jobs]]\nname = '{name}'\nschedule = '{schedule}'\ncommand = {command}\n")
    }

    fn parse(text: &str) -> Result<Jobs, JobsFileError> {
        TomlParser.parse(text)
    }

    fn error(text: &str) -> String {
        parse(text).unwrap_err().to_string()
    }

    #[test]
    fn parses_jobs_in_file_order() {
        let text = job("backup", "*/15 * * * *", "['backup', '--full']")
            + &job("report", "0 9 * * 1-5", "['report']");
        let jobs = parse(&text).unwrap();
        let jobs: Vec<&Job> = jobs.iter().collect();

        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].name(), "backup");
        assert_eq!(jobs[0].schedule(), &"*/15 * * * *".parse().unwrap());
        assert_eq!(jobs[0].program(), "backup");
        assert_eq!(jobs[0].args(), ["--full"]);
        assert_eq!(jobs[1].name(), "report");
        assert!(jobs[1].args().is_empty());
    }

    #[test]
    fn rejects_invalid_jobs() {
        for (text, message) in [
            (
                job("backup", "60 * * * *", "['backup']"),
                "invalid job 'backup': invalid minute: 60 is not between 0 and 59",
            ),
            (
                job("backup", "* * * * *", "[]"),
                "invalid job 'backup': command is empty",
            ),
            (
                job("backup", "* * * * *", "['']"),
                "invalid job 'backup': command is empty",
            ),
            (
                job(" ", "* * * * *", "['backup']"),
                "invalid job ' ': name is empty",
            ),
        ] {
            assert_eq!(error(&text), message);
        }
    }

    #[test]
    fn rejects_duplicate_names() {
        let backup = job("backup", "* * * * *", "['backup']");
        assert_eq!(
            error(&backup.repeat(2)),
            "job 'backup' is defined more than once"
        );
    }

    #[test]
    fn rejects_invalid_format() {
        let unknown_key = job("backup", "* * * * *", "['backup']") + "timezone = 'UTC'\n";

        for text in ["", "not toml", "[[jobs]]\nname = 'backup'", &unknown_key] {
            assert!(
                matches!(parse(text), Err(JobsFileError::InvalidFormat(_))),
                "unexpected result for '{text}'"
            );
        }
    }
}

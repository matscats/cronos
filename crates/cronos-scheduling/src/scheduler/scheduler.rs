use chrono::{DateTime, Utc};

use super::DueJobs;
use crate::job::{Job, Jobs};

pub struct Scheduler {
    jobs: Jobs,
}

impl Scheduler {
    pub fn new(jobs: Jobs) -> Self {
        Self { jobs }
    }

    pub fn next_after(&self, after: DateTime<Utc>) -> Option<DueJobs<'_>> {
        let next_run = |job: &Job| job.schedule().next_after(after);

        let time = self.jobs.iter().filter_map(next_run).min()?;
        let jobs = self
            .jobs
            .iter()
            .filter(|job| next_run(job) == Some(time))
            .collect();

        Some(DueJobs::new(time, jobs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scheduler(jobs: &[(&str, &str)]) -> Scheduler {
        let jobs = jobs
            .iter()
            .map(|(name, schedule)| {
                let command = vec!["true".to_string()];
                Job::new(name.to_string(), schedule.parse().unwrap(), command).unwrap()
            })
            .collect();

        Scheduler::new(Jobs::new(jobs).unwrap())
    }

    fn time(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    fn names<'a>(due: &'a DueJobs) -> Vec<&'a str> {
        due.iter().map(Job::name).collect()
    }

    #[test]
    fn returns_only_the_earliest_jobs() {
        let scheduler = scheduler(&[("hourly", "0 * * * *"), ("half", "*/30 * * * *")]);

        let due = scheduler.next_after(time("2027-01-01T10:00:00Z")).unwrap();
        assert_eq!(due.time(), time("2027-01-01T10:30:00Z"));
        assert_eq!(names(&due), ["half"]);

        let due = scheduler.next_after(due.time()).unwrap();
        assert_eq!(due.time(), time("2027-01-01T11:00:00Z"));
        assert_eq!(names(&due), ["hourly", "half"]);
    }

    #[test]
    fn ignores_jobs_that_never_run() {
        let now = time("2027-01-01T10:00:00Z");

        let due = scheduler(&[("never", "0 0 31 2 *"), ("hourly", "0 * * * *")]);
        assert_eq!(names(&due.next_after(now).unwrap()), ["hourly"]);

        assert!(
            scheduler(&[("never", "0 0 31 2 *")])
                .next_after(now)
                .is_none()
        );
        assert!(scheduler(&[]).next_after(now).is_none());
    }
}

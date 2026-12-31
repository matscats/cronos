use chrono::{DateTime, TimeDelta, Utc};

use crate::job::Job;

const MAX_DELAY: TimeDelta = TimeDelta::minutes(1);

pub struct DueJobs<'a> {
    time: DateTime<Utc>,
    jobs: Vec<&'a Job>,
}

impl<'a> DueJobs<'a> {
    pub(super) fn new(time: DateTime<Utc>, jobs: Vec<&'a Job>) -> Self {
        Self { time, jobs }
    }

    pub fn time(&self) -> DateTime<Utc> {
        self.time
    }

    pub fn iter(&self) -> impl Iterator<Item = &Job> {
        self.jobs.iter().copied()
    }

    pub fn is_missed(&self, now: DateTime<Utc>) -> bool {
        now - self.time >= MAX_DELAY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    #[test]
    fn jobs_are_missed_after_one_minute() {
        let due = DueJobs::new(time("2027-01-01T11:00:00Z"), vec![]);

        assert!(!due.is_missed(time("2027-01-01T10:59:59Z")));
        assert!(!due.is_missed(time("2027-01-01T11:00:59Z")));
        assert!(due.is_missed(time("2027-01-01T11:01:00Z")));
    }
}

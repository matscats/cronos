use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, Utc};

use super::{Launch, LaunchEvent};

#[derive(Debug, Default)]
pub struct LaunchHistory {
    last_times: HashMap<String, DateTime<Utc>>,
    unfinished: BTreeSet<Launch>,
}

impl LaunchHistory {
    pub fn apply(&mut self, event: &LaunchEvent) {
        match event {
            LaunchEvent::Started(launch) => {
                self.last_times
                    .insert(launch.job().to_string(), launch.scheduled_time());
                self.unfinished.insert(launch.clone());
            }
            LaunchEvent::Finished { launch, .. } => {
                self.unfinished.remove(launch);
            }
        }
    }

    pub fn can_start(&self, launch: &Launch) -> bool {
        self.last_times
            .get(launch.job())
            .is_none_or(|last_time| launch.scheduled_time() > *last_time)
    }

    pub fn unfinished(&self) -> impl Iterator<Item = &Launch> {
        self.unfinished.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::super::Outcome;
    use super::*;

    fn launch(job: &str, time: &str) -> Launch {
        let time = format!("2027-01-01T{time}:00Z").parse().unwrap();
        Launch::new(job.to_string(), time)
    }

    fn started(job: &str, time: &str) -> LaunchEvent {
        LaunchEvent::Started(launch(job, time))
    }

    fn finished(job: &str, time: &str, outcome: Outcome) -> LaunchEvent {
        LaunchEvent::Finished {
            launch: launch(job, time),
            outcome,
        }
    }

    fn history(events: &[LaunchEvent]) -> LaunchHistory {
        let mut history = LaunchHistory::default();
        events.iter().for_each(|event| history.apply(event));
        history
    }

    fn unfinished(history: &LaunchHistory) -> Vec<Launch> {
        history.unfinished().cloned().collect()
    }

    #[test]
    fn launches_are_unfinished_until_they_finish() {
        let history = history(&[
            started("backup", "10:00"),
            started("report", "10:00"),
            finished("backup", "10:00", Outcome::Failed),
        ]);

        assert_eq!(unfinished(&history), [launch("report", "10:00")]);
    }

    #[test]
    fn tracks_overlapping_launches_of_the_same_job() {
        let history = history(&[
            started("backup", "10:00"),
            started("backup", "10:01"),
            finished("backup", "10:01", Outcome::Succeeded),
        ]);

        assert_eq!(unfinished(&history), [launch("backup", "10:00")]);
    }

    #[test]
    fn jobs_only_start_after_their_last_launch() {
        let history = history(&[
            started("backup", "10:00"),
            finished("backup", "10:00", Outcome::Unknown),
        ]);

        assert!(!history.can_start(&launch("backup", "09:59")));
        assert!(!history.can_start(&launch("backup", "10:00")));
        assert!(history.can_start(&launch("backup", "10:01")));
        assert!(history.can_start(&launch("report", "09:59")));
    }
}

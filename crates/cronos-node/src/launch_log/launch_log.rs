use std::path::Path;

use super::LaunchLogError;
use crate::wal::Wal;
use cronos_scheduling::launch::{LaunchEvent, LaunchHistory};

#[derive(Debug)]
pub struct LaunchLog {
    wal: Wal,
    history: LaunchHistory,
}

impl LaunchLog {
    pub fn open(directory: &Path) -> Result<Self, LaunchLogError> {
        let (wal, payloads) = Wal::open(directory)?;
        let mut history = LaunchHistory::default();

        for (index, payload) in payloads.iter().enumerate() {
            history.apply(&Self::decode(payload, index + 1)?);
        }

        Ok(Self { wal, history })
    }

    pub fn record(&mut self, event: &LaunchEvent) -> Result<(), LaunchLogError> {
        let payload = serde_json::to_string(event).expect("a launch event always fits in JSON");

        self.wal.append(&payload)?;
        self.history.apply(event);

        Ok(())
    }

    pub fn history(&self) -> &LaunchHistory {
        &self.history
    }

    fn decode(payload: &str, line: usize) -> Result<LaunchEvent, LaunchLogError> {
        serde_json::from_str(payload).map_err(|error| LaunchLogError::InvalidEvent {
            line,
            message: error.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;
    use cronos_scheduling::launch::{Launch, Outcome};

    fn launch(job: &str) -> Launch {
        Launch::new(job.to_string(), "2027-01-01T10:00:00Z".parse().unwrap())
    }

    fn unfinished(log: &LaunchLog) -> Vec<Launch> {
        log.history().unfinished().cloned().collect()
    }

    #[test]
    fn rebuilds_the_history_when_reopened() {
        let directory = tempdir().unwrap();
        let mut log = LaunchLog::open(directory.path()).unwrap();
        for event in [
            LaunchEvent::Started(launch("backup")),
            LaunchEvent::Started(launch("two\nlines")),
            LaunchEvent::Finished {
                launch: launch("backup"),
                outcome: Outcome::Succeeded,
            },
        ] {
            log.record(&event).unwrap();
        }
        assert_eq!(unfinished(&log), [launch("two\nlines")]);
        drop(log);

        let log = LaunchLog::open(directory.path()).unwrap();
        assert_eq!(unfinished(&log), [launch("two\nlines")]);
        assert!(!log.history().can_start(&launch("backup")));
    }

    #[test]
    fn rejects_an_unknown_event() {
        let directory = tempdir().unwrap();
        let (mut wal, _) = Wal::open(directory.path()).unwrap();
        wal.append(r#"{"Paused":{}}"#).unwrap();
        drop(wal);

        let error = LaunchLog::open(directory.path()).unwrap_err();
        assert!(matches!(
            error,
            LaunchLogError::InvalidEvent { line: 1, .. }
        ));
    }
}

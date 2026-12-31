use chrono::Utc;

use super::DaemonError;
use super::clock::sleep_until;
use super::launches::Launches;
use super::log::{log, log_result};
use crate::scheduler::Scheduler;

pub struct Daemon {
    scheduler: Scheduler,
    launches: Launches,
}

impl Daemon {
    pub fn new(scheduler: Scheduler) -> Self {
        Self {
            scheduler,
            launches: Launches::default(),
        }
    }

    pub async fn run(mut self) -> Result<(), DaemonError> {
        let mut after = Utc::now();

        loop {
            let due = self
                .scheduler
                .next_after(after)
                .ok_or(DaemonError::NothingToRun)?;

            tokio::select! {
                Some(finished) = self.launches.next_finished() => {
                    let (launch, result) = finished?;
                    log_result(&launch, &result);
                    continue;
                }
                () = sleep_until(due.time()) => {}
            }

            let now = Utc::now();
            if due.is_missed(now) {
                due.iter()
                    .for_each(|job| log(job.name(), "missed, skipping"));
                after = now;
                continue;
            }

            due.iter()
                .for_each(|job| self.launches.start(job, due.time()));
            after = due.time();
        }
    }
}

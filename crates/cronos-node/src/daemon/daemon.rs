use chrono::Utc;

use super::DaemonError;
use super::clock::sleep_until;
use super::finished_task::FinishedTask;
use super::log::log;
use super::running_tasks::RunningTasks;
use crate::launch_log::{LaunchLog, LaunchLogError};
use cronos_scheduling::launch::{Launch, LaunchEvent, Outcome};
use cronos_scheduling::scheduler::{DueJobs, Scheduler};

pub struct Daemon {
    scheduler: Scheduler,
    launch_log: LaunchLog,
    running_tasks: RunningTasks,
}

impl Daemon {
    pub fn new(scheduler: Scheduler, launch_log: LaunchLog) -> Self {
        Self {
            scheduler,
            launch_log,
            running_tasks: RunningTasks::default(),
        }
    }

    pub async fn run(mut self) -> Result<(), DaemonError> {
        close_uncertain_launches(&mut self.launch_log)?;

        let mut after = Utc::now();

        loop {
            let due = self
                .scheduler
                .next_after(after)
                .ok_or(DaemonError::NothingToRun)?;

            tokio::select! {
                Some(finished) = self.running_tasks.next_finished() => {
                    record_finished(&finished?, &mut self.launch_log)?;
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

            start_due_jobs(&due, &mut self.launch_log, &mut self.running_tasks)?;
            after = due.time();
        }
    }
}

fn close_uncertain_launches(launch_log: &mut LaunchLog) -> Result<(), LaunchLogError> {
    let uncertain: Vec<Launch> = launch_log.history().unfinished().cloned().collect();

    for launch in uncertain {
        launch_log.record(&LaunchEvent::Finished {
            launch: launch.clone(),
            outcome: Outcome::Unknown,
        })?;

        let time = launch.scheduled_time().format("%F %T");

        log(
            launch.job(),
            &format!("launch of {time} is uncertain, not repeating"),
        );
    }

    Ok(())
}

fn record_finished(
    finished: &FinishedTask,
    launch_log: &mut LaunchLog,
) -> Result<(), LaunchLogError> {
    launch_log.record(&finished.event())?;
    log(finished.job(), &finished.message());

    Ok(())
}

fn start_due_jobs(
    due: &DueJobs,
    launch_log: &mut LaunchLog,
    running_tasks: &mut RunningTasks,
) -> Result<(), LaunchLogError> {
    for job in due.iter() {
        let launch = Launch::new(job.name().to_string(), due.time());

        if !launch_log.history().can_start(&launch) {
            log(job.name(), "already launched, skipping");
            continue;
        }

        launch_log.record(&LaunchEvent::Started(launch.clone()))?;

        log(job.name(), "starting");

        running_tasks.start(job.clone(), launch);
    }

    Ok(())
}

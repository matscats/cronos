use std::io;
use std::process::ExitStatus;

use chrono::{DateTime, Utc};
use tokio::task::{JoinError, JoinSet};

use super::log::log;
use crate::executor::execute;
use crate::job::Job;
use crate::launch::Launch;

type LaunchResult = (Launch, io::Result<ExitStatus>);

#[derive(Default)]
pub(super) struct Launches {
    tasks: JoinSet<LaunchResult>,
}

impl Launches {
    pub(super) fn start(&mut self, job: &Job, scheduled_time: DateTime<Utc>) {
        let job = job.clone();
        let launch = Launch::new(job.name().to_string(), scheduled_time);

        log(launch.job(), "starting");
        self.tasks
            .spawn(async move { (launch, execute(&job).await) });
    }

    pub(super) async fn next_finished(&mut self) -> Option<Result<LaunchResult, JoinError>> {
        self.tasks.join_next().await
    }
}

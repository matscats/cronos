use tokio::task::{JoinError, JoinSet};

use super::finished_task::FinishedTask;
use crate::executor::execute;
use cronos_scheduling::job::Job;
use cronos_scheduling::launch::Launch;

#[derive(Default)]
pub(super) struct RunningTasks {
    tasks: JoinSet<FinishedTask>,
}

impl RunningTasks {
    pub(super) fn start(&mut self, job: Job, launch: Launch) {
        self.tasks
            .spawn(async move { FinishedTask::new(launch, execute(&job).await) });
    }

    pub(super) async fn next_finished(&mut self) -> Option<Result<FinishedTask, JoinError>> {
        self.tasks.join_next().await
    }
}

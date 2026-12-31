use std::io;
use std::process::ExitStatus;

use cronos_scheduling::launch::{Launch, LaunchEvent, Outcome};

pub(super) struct FinishedTask {
    launch: Launch,
    result: io::Result<ExitStatus>,
}

impl FinishedTask {
    pub(super) fn new(launch: Launch, result: io::Result<ExitStatus>) -> Self {
        Self { launch, result }
    }

    pub(super) fn job(&self) -> &str {
        self.launch.job()
    }

    pub(super) fn message(&self) -> String {
        match &self.result {
            Ok(status) => format!("finished, {status}"),
            Err(error) => format!("could not start: {error}"),
        }
    }

    pub(super) fn event(&self) -> LaunchEvent {
        LaunchEvent::Finished {
            launch: self.launch.clone(),
            outcome: self.outcome(),
        }
    }

    fn outcome(&self) -> Outcome {
        match &self.result {
            Ok(status) if status.success() => Outcome::Succeeded,
            Ok(_) => Outcome::Failed,
            Err(_) => Outcome::CouldNotStart,
        }
    }
}

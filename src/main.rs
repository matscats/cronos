use std::error::Error;
use std::process::ExitCode;

use cronos::daemon::Daemon;
use cronos::jobs_file::{TomlParser, load_jobs};
use cronos::scheduler::Scheduler;

#[tokio::main]
async fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: cronos <jobs file>");
        return ExitCode::FAILURE;
    };

    match run(&path).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(path: &str) -> Result<(), Box<dyn Error>> {
    let jobs = load_jobs(path, &TomlParser)?;

    Ok(Daemon::new(Scheduler::new(jobs)).run().await?)
}

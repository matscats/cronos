use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

use cronos_node::daemon::Daemon;
use cronos_node::jobs_file::{TomlParser, load_jobs};
use cronos_node::launch_log::LaunchLog;
use cronos_scheduling::scheduler::Scheduler;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [jobs_file, data_directory] = args.as_slice() else {
        eprintln!("usage: cronos <jobs file> <data directory>");
        return ExitCode::FAILURE;
    };

    match run(jobs_file, Path::new(data_directory)).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(jobs_file: &str, data_directory: &Path) -> Result<(), Box<dyn Error>> {
    let scheduler = Scheduler::new(load_jobs(jobs_file, &TomlParser)?);
    let launch_log = LaunchLog::open(data_directory)?;

    Ok(Daemon::new(scheduler, launch_log).run().await?)
}

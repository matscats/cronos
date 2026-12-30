use std::error::Error;
use std::fs;
use std::process::ExitCode;

use chrono::Utc;
use cronos::job::{Job, Jobs};

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: cronos <jobs file>");
        return ExitCode::FAILURE;
    };

    match run(&path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(path: &str) -> Result<(), Box<dyn Error>> {
    let text = fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))?;
    let jobs: Jobs = text.parse()?;

    jobs.iter().for_each(print_next_run);

    Ok(())
}

fn print_next_run(job: &Job) {
    match job.schedule().next_after(Utc::now()) {
        Some(run) => println!("{}: {run}", job.name()),
        None => println!("{}: never runs", job.name()),
    }
}

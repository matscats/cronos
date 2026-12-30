use std::error::Error;
use std::fs;
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use chrono::{DateTime, Utc};
use cronos::executor::execute;
use cronos::job::{Job, Jobs, JobsParser, TomlParser};
use cronos::scheduler::Scheduler;

const CLOCK_CHECK_INTERVAL: Duration = Duration::from_secs(1);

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
    let jobs = load_jobs(path, &TomlParser)?;

    run_scheduler(&Scheduler::new(jobs));

    Err("no job will ever run".into())
}

fn load_jobs(path: &str, parser: &impl JobsParser) -> Result<Jobs, Box<dyn Error>> {
    let text = fs::read_to_string(path).map_err(|error| format!("cannot read {path}: {error}"))?;

    Ok(parser.parse(&text)?)
}

fn run_scheduler(scheduler: &Scheduler) {
    let mut after = Utc::now();

    while let Some(due) = scheduler.next_after(after) {
        sleep_until(due.time());

        let now = Utc::now();
        if due.is_missed(now) {
            due.iter().for_each(|job| log(job, "missed, skipping"));
            after = now;
            continue;
        }

        due.iter().cloned().for_each(launch);
        after = due.time();
    }
}

// Short sleeps notice when the computer was suspended or its clock changed.
fn sleep_until(time: DateTime<Utc>) {
    while let Ok(remaining) = (time - Utc::now()).to_std() {
        thread::sleep(remaining.min(CLOCK_CHECK_INTERVAL));
    }
}

fn launch(job: Job) {
    thread::spawn(move || {
        log(&job, "starting");

        match execute(&job) {
            Ok(status) => log(&job, &format!("finished, {status}")),
            Err(error) => log(&job, &format!("could not start: {error}")),
        }
    });
}

fn log(job: &Job, message: &str) {
    println!("{} {}: {message}", Utc::now().format("%F %T"), job.name());
}

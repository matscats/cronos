use std::io;
use std::process::ExitStatus;

use chrono::Utc;

use crate::launch::Launch;

pub(super) fn log(job: &str, message: &str) {
    println!("{} {job}: {message}", Utc::now().format("%F %T"));
}

pub(super) fn log_result(launch: &Launch, result: &io::Result<ExitStatus>) {
    match result {
        Ok(status) => log(launch.job(), &format!("finished, {status}")),
        Err(error) => log(launch.job(), &format!("could not start: {error}")),
    }
}

use std::io;
use std::process::{Command, ExitStatus, Stdio};

use crate::job::Job;

pub fn execute(job: &Job) -> io::Result<ExitStatus> {
    Command::new(job.program())
        .args(job.args())
        .stdin(Stdio::null())
        .status()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(command: &[&str]) -> io::Result<ExitStatus> {
        let command = command.iter().map(|part| part.to_string()).collect();
        let schedule = "* * * * *".parse().unwrap();
        execute(&Job::new("test".to_string(), schedule, command).unwrap())
    }

    #[test]
    fn reports_the_exit_status() {
        assert!(run(&["true"]).unwrap().success());
        assert_eq!(run(&["sh", "-c", "exit 3"]).unwrap().code(), Some(3));
    }

    #[test]
    fn fails_when_the_program_does_not_exist() {
        let error = run(&["cronos-missing-program"]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}

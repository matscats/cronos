use std::io;
use std::process::{ExitStatus, Stdio};

use tokio::process::Command;

use cronos_scheduling::job::Job;

pub async fn execute(job: &Job) -> io::Result<ExitStatus> {
    Command::new(job.program())
        .args(job.args())
        .stdin(Stdio::null())
        .status()
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn run(command: &[&str]) -> io::Result<ExitStatus> {
        let command = command.iter().map(|part| part.to_string()).collect();
        let schedule = "* * * * *".parse().unwrap();
        execute(&Job::new("test".to_string(), schedule, command).unwrap()).await
    }

    #[tokio::test]
    async fn reports_the_exit_status() {
        assert!(run(&["true"]).await.unwrap().success());
        assert_eq!(run(&["sh", "-c", "exit 3"]).await.unwrap().code(), Some(3));
    }

    #[tokio::test]
    async fn fails_when_the_program_does_not_exist() {
        let error = run(&["cronos-missing-program"]).await.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}

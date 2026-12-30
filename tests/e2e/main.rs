use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

fn cronos() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cronos"))
}

fn fixture(name: &str) -> String {
    format!("{}/tests/e2e/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn assert_fails(command: &mut Command, message: &str) {
    let output = command.output().unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr.trim_end(), message);
}

#[test]
fn requires_a_jobs_file() {
    assert_fails(&mut cronos(), "usage: cronos <jobs file>");
}

#[test]
fn reports_a_missing_file() {
    assert_fails(
        cronos().arg("missing.toml"),
        "error: cannot read missing.toml: No such file or directory (os error 2)",
    );
}

#[test]
fn reports_an_invalid_job() {
    assert_fails(
        cronos().arg(fixture("invalid_schedule.toml")),
        "error: invalid job 'report': invalid hour: 99 is not between 0 and 23",
    );
}

#[test]
fn stops_when_no_job_will_ever_run() {
    assert_fails(
        cronos().arg(fixture("never_runs.toml")),
        "error: no job will ever run",
    );
}

#[test]
#[ignore = "waits up to one minute for the job"]
fn runs_a_due_job() {
    let mut process = cronos()
        .arg(fixture("heartbeat.toml"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    let stdout = BufReader::new(process.stdout.take().unwrap());
    let lines: Vec<String> = stdout.lines().take(3).map(Result::unwrap).collect();
    process.kill().unwrap();
    process.wait().unwrap();

    assert_eq!(lines.len(), 3);
    assert!(lines[0].ends_with("heartbeat: starting"));
    assert_eq!(lines[1], "still alive");
    assert!(lines[2].ends_with("heartbeat: finished, exit status: 0"));
}

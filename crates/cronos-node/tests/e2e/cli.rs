use tempfile::tempdir;

use crate::support::{assert_fails, cronos, cronos_with, first_lines_then_kill};

#[test]
fn requires_both_arguments() {
    let usage = "usage: cronos <jobs file> <data directory>";

    assert_fails(cronos(&[]), usage);
    assert_fails(cronos(&["jobs.toml"]), usage);
}

#[test]
fn reports_a_missing_file() {
    assert_fails(
        cronos(&["missing.toml", "unused"]),
        "error: cannot read missing.toml: No such file or directory (os error 2)",
    );
}

#[test]
fn reports_an_invalid_job() {
    let data = tempdir().unwrap();
    assert_fails(
        cronos_with("invalid_schedule.toml", data.path()),
        "error: invalid job 'report': invalid hour: 99 is not between 0 and 23",
    );
}

#[test]
fn stops_when_no_job_will_ever_run() {
    let data = tempdir().unwrap();
    assert_fails(
        cronos_with("never_runs.toml", data.path()),
        "error: no job will ever run",
    );
}

#[test]
#[ignore = "waits up to one minute for the job"]
fn runs_a_due_job() {
    let data = tempdir().unwrap();
    let lines = first_lines_then_kill(cronos_with("heartbeat.toml", data.path()), 3);

    assert_eq!(lines.len(), 3);
    assert!(lines[0].ends_with("heartbeat: starting"));
    assert_eq!(lines[1], "still alive");
    assert!(lines[2].ends_with("heartbeat: finished, exit status: 0"));
}

use std::fs;
use std::path::Path;

use cronos_node::launch_log::LaunchLog;
use cronos_scheduling::launch::{Launch, LaunchEvent, Outcome};
use tempfile::tempdir;

use crate::support::{assert_fails, cronos_with, first_lines_then_kill};

fn recover(data: &Path) -> String {
    let output = assert_fails(
        cronos_with("never_runs.toml", data),
        "error: no job will ever run",
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn reports_an_uncertain_launch_once() {
    let data = tempdir().unwrap();
    let launch = Launch::new(
        "backup".to_string(),
        "2027-01-01T10:00:00Z".parse().unwrap(),
    );
    let mut log = LaunchLog::open(data.path()).unwrap();
    log.record(&LaunchEvent::Started(launch)).unwrap();
    drop(log);

    let message = "backup: launch of 2027-01-01 10:00:00 is uncertain, not repeating\n";
    assert!(recover(data.path()).ends_with(message));
    assert_eq!(recover(data.path()), "");
}

#[test]
fn refuses_a_corrupted_wal() {
    let data = tempdir().unwrap();
    fs::write(data.path().join("cronos.wal"), "damaged\n").unwrap();

    assert_fails(
        cronos_with("heartbeat.toml", data.path()),
        "error: the WAL is corrupted at line 1",
    );
}

#[test]
fn refuses_a_data_directory_in_use() {
    let data = tempdir().unwrap();
    let _owner = LaunchLog::open(data.path()).unwrap();

    assert_fails(
        cronos_with("heartbeat.toml", data.path()),
        "error: the data directory is in use by another process",
    );
}

#[test]
#[ignore = "waits up to one minute for the job"]
fn recovers_after_being_killed_during_a_job() {
    let data = tempdir().unwrap();
    let lines = first_lines_then_kill(cronos_with("slow_job.toml", data.path()), 1);
    assert!(lines[0].ends_with("slow: starting"));

    let output = recover(data.path());
    assert_eq!(output.lines().count(), 1);
    assert!(output.ends_with("is uncertain, not repeating\n"));
    assert_eq!(recover(data.path()), "");
}

#[test]
#[ignore = "waits up to one minute for the job"]
fn does_not_repeat_a_launch_when_the_clock_goes_back() {
    let data = tempdir().unwrap();
    let launch = Launch::new(
        "heartbeat".to_string(),
        "2999-01-01T00:00:00Z".parse().unwrap(),
    );
    let mut log = LaunchLog::open(data.path()).unwrap();
    log.record(&LaunchEvent::Started(launch.clone())).unwrap();
    log.record(&LaunchEvent::Finished {
        launch,
        outcome: Outcome::Succeeded,
    })
    .unwrap();
    drop(log);

    let lines = first_lines_then_kill(cronos_with("heartbeat.toml", data.path()), 1);
    assert!(lines[0].ends_with("heartbeat: already launched, skipping"));
}

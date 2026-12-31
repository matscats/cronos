use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const OUTPUT_TIMEOUT: Duration = Duration::from_secs(75);

pub fn cronos(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_cronos"));
    command.args(args);
    command
}

pub fn cronos_with(fixture: &str, data: &Path) -> Command {
    let jobs = format!(
        "{}/tests/e2e/fixtures/{fixture}",
        env!("CARGO_MANIFEST_DIR")
    );
    cronos(&[&jobs, data.to_str().unwrap()])
}

pub fn assert_fails(mut command: Command, message: &str) -> Output {
    let output = command.output().unwrap();
    let stderr = String::from_utf8(output.stderr.clone()).unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr.trim_end(), message);
    output
}

pub fn first_lines_then_kill(mut command: Command, count: usize) -> Vec<String> {
    let mut process = command.stdout(Stdio::piped()).spawn().unwrap();
    let stdout = BufReader::new(process.stdout.take().unwrap());
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || {
        let lines: Vec<String> = stdout.lines().take(count).map(Result::unwrap).collect();
        sender.send(lines)
    });

    let lines = receiver.recv_timeout(OUTPUT_TIMEOUT);
    process.kill().unwrap();
    process.wait().unwrap();
    lines.expect("cronos did not print the expected lines in time")
}

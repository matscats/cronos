use std::iter;
use std::process::ExitCode;

use chrono::Utc;
use cronos::cron::CronExpression;

const PREVIEW_RUNS: usize = 5;

fn main() -> ExitCode {
    let Some(text) = std::env::args().nth(1) else {
        eprintln!("usage: cronos \"<cron expression>\"");
        return ExitCode::FAILURE;
    };

    match text.parse::<CronExpression>() {
        Ok(expression) => {
            print_next_runs(&expression);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn print_next_runs(expression: &CronExpression) {
    let Some(first) = expression.next_after(Utc::now()) else {
        println!("this expression never runs");
        return;
    };

    iter::successors(Some(first), |run| expression.next_after(*run))
        .take(PREVIEW_RUNS)
        .for_each(|run| println!("{run}"));
}

use std::process::ExitCode;

use cronos::cron::CronExpression;

fn main() -> ExitCode {
    let Some(text) = std::env::args().nth(1) else {
        eprintln!("usage: cronos \"<cron expression>\"");
        return ExitCode::FAILURE;
    };

    match text.parse::<CronExpression>() {
        Ok(expression) => {
            println!("{expression:?}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

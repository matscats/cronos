use chrono::Utc;

pub(super) fn log(job: &str, message: &str) {
    println!("{} {job}: {message}", Utc::now().format("%F %T"));
}

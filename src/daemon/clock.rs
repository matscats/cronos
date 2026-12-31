use std::time::Duration;

use chrono::{DateTime, Utc};
use tokio::time::sleep;

const CHECK_INTERVAL: Duration = Duration::from_secs(1);

pub(super) async fn sleep_until(time: DateTime<Utc>) {
    while let Ok(remaining) = (time - Utc::now()).to_std() {
        sleep(remaining.min(CHECK_INTERVAL)).await;
    }
}

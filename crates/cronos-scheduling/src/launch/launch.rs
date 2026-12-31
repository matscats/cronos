use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Launch {
    job: String,
    scheduled_time: DateTime<Utc>,
}

impl Launch {
    pub fn new(job: String, scheduled_time: DateTime<Utc>) -> Self {
        Self {
            job,
            scheduled_time,
        }
    }

    pub fn job(&self) -> &str {
        &self.job
    }

    pub fn scheduled_time(&self) -> DateTime<Utc> {
        self.scheduled_time
    }
}

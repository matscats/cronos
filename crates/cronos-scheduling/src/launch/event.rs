use serde::{Deserialize, Serialize};

use super::Launch;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaunchEvent {
    Started(Launch),
    Finished {
        #[serde(flatten)]
        launch: Launch,
        outcome: Outcome,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Succeeded,
    Failed,
    CouldNotStart,
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_format(event: LaunchEvent, json: &str) {
        assert_eq!(serde_json::to_string(&event).unwrap(), json);
        assert_eq!(serde_json::from_str::<LaunchEvent>(json).unwrap(), event);
    }

    #[test]
    fn keeps_the_stored_format() {
        let launch = Launch::new(
            "backup".to_string(),
            "2027-01-01T10:00:00Z".parse().unwrap(),
        );

        assert_format(
            LaunchEvent::Started(launch.clone()),
            r#"{"Started":{"job":"backup","scheduled_time":"2027-01-01T10:00:00Z"}}"#,
        );
        assert_format(
            LaunchEvent::Finished {
                launch,
                outcome: Outcome::Succeeded,
            },
            r#"{"Finished":{"job":"backup","scheduled_time":"2027-01-01T10:00:00Z","outcome":"Succeeded"}}"#,
        );
    }
}

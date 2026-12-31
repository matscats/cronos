use cronos_raft::log::{Entry, LogIndex};
use cronos_raft::protocol::PersistentState;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum StoredRecord<C> {
    State(PersistentState),
    Entries {
        from: LogIndex,
        entries: Vec<Entry<C>>,
    },
}

#[cfg(test)]
mod tests {
    use cronos_raft::log::Payload;
    use cronos_raft::protocol::{NodeId, Term};

    use super::*;

    fn assert_format(record: StoredRecord<String>, json: &str) {
        assert_eq!(serde_json::to_string(&record).unwrap(), json);
        assert_eq!(
            serde_json::from_str::<StoredRecord<String>>(json).unwrap(),
            record
        );
    }

    #[test]
    fn keeps_the_stored_format() {
        let term = Term::default().next();

        assert_format(
            StoredRecord::State(PersistentState {
                term,
                voted_for: Some(NodeId::new(2)),
            }),
            r#"{"State":{"term":1,"voted_for":2}}"#,
        );
        assert_format(
            StoredRecord::Entries {
                from: LogIndex::new(3),
                entries: vec![
                    Entry {
                        term,
                        payload: Payload::Noop,
                    },
                    Entry {
                        term,
                        payload: Payload::Command("backup".to_string()),
                    },
                ],
            },
            r#"{"Entries":{"from":3,"entries":[{"term":1,"payload":"Noop"},{"term":1,"payload":{"Command":"backup"}}]}}"#,
        );
    }
}

use std::marker::PhantomData;
use std::path::Path;

use cronos_raft::log::{Entry, LogIndex};
use cronos_raft::protocol::PersistentState;
use cronos_wal::Wal;
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::stored_record::StoredRecord;
use super::{Recovered, StorageError};

#[derive(Debug)]
pub struct RaftStorage<C> {
    wal: Wal,
    command: PhantomData<C>,
}

impl<C: Serialize + DeserializeOwned> RaftStorage<C> {
    pub fn open(directory: &Path) -> Result<(Self, Recovered<C>), StorageError> {
        let (wal, payloads) = Wal::open(directory)?;
        let mut recovered = Recovered::empty();

        for (index, payload) in payloads.iter().enumerate() {
            serde_json::from_str(payload)
                .map_err(|error| error.to_string())
                .and_then(|record| recovered.apply(record))
                .map_err(|message| StorageError::InvalidRecord {
                    line: index + 1,
                    message,
                })?;
        }

        let storage = Self {
            wal,
            command: PhantomData,
        };
        Ok((storage, recovered))
    }

    pub fn save_state(&mut self, state: PersistentState) -> Result<(), StorageError> {
        self.append(&StoredRecord::State(state))
    }

    pub fn save_entries(
        &mut self,
        from: LogIndex,
        entries: Vec<Entry<C>>,
    ) -> Result<(), StorageError> {
        self.append(&StoredRecord::Entries { from, entries })
    }

    fn append(&mut self, record: &StoredRecord<C>) -> Result<(), StorageError> {
        let payload = serde_json::to_string(record).expect("a Raft record always fits in JSON");
        self.wal.append(&payload)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use cronos_raft::log::{Log, Payload};
    use cronos_raft::protocol::{NodeId, Term};
    use tempfile::tempdir;

    use super::*;

    type Storage = RaftStorage<String>;

    fn entries(commands: &[&str]) -> Vec<Entry<String>> {
        commands
            .iter()
            .map(|command| Entry {
                term: Term::default().next(),
                payload: Payload::Command(command.to_string()),
            })
            .collect()
    }

    fn state(voted_for: u64) -> PersistentState {
        PersistentState {
            term: Term::default().next(),
            voted_for: Some(NodeId::new(voted_for)),
        }
    }

    #[test]
    fn a_new_node_starts_empty() {
        let directory = tempdir().unwrap();
        let (_, recovered) = Storage::open(directory.path()).unwrap();

        assert_eq!(recovered.state(), PersistentState::default());
        assert_eq!(recovered.into_log(), Log::new(vec![]));
    }

    #[test]
    fn recovers_the_last_state_and_the_replaced_entries() {
        let directory = tempdir().unwrap();
        let (mut storage, _) = Storage::open(directory.path()).unwrap();
        storage.save_state(state(1)).unwrap();
        storage
            .save_entries(LogIndex::new(1), entries(&["a", "b", "c"]))
            .unwrap();
        storage.save_state(state(2)).unwrap();
        storage
            .save_entries(LogIndex::new(2), entries(&["x"]))
            .unwrap();
        storage
            .save_entries(LogIndex::new(3), entries(&["line\nbreak"]))
            .unwrap();
        drop(storage);

        let (_, recovered) = Storage::open(directory.path()).unwrap();
        assert_eq!(recovered.state(), state(2));
        assert_eq!(
            recovered.into_log(),
            Log::new(entries(&["a", "x", "line\nbreak"]))
        );
    }

    #[test]
    fn refuses_a_record_that_leaves_a_gap() {
        for from in [0, 3] {
            let directory = tempdir().unwrap();
            let (mut storage, _) = Storage::open(directory.path()).unwrap();
            storage
                .save_entries(LogIndex::new(1), entries(&["a"]))
                .unwrap();
            storage
                .save_entries(LogIndex::new(from), entries(&["b"]))
                .unwrap();
            drop(storage);

            let error = Storage::open(directory.path()).unwrap_err();
            assert!(matches!(error, StorageError::InvalidRecord { line: 2, .. }));
        }
    }

    #[test]
    fn refuses_records_of_another_program() {
        let directory = tempdir().unwrap();
        let (mut wal, _) = Wal::open(directory.path()).unwrap();
        wal.append(r#"{"Started":{"job":"backup"}}"#).unwrap();
        drop(wal);

        let error = Storage::open(directory.path()).unwrap_err();
        assert!(matches!(error, StorageError::InvalidRecord { line: 1, .. }));
    }
}

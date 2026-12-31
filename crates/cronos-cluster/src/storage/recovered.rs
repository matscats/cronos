use cronos_raft::log::{Entry, Log, LogIndex};
use cronos_raft::protocol::PersistentState;

use super::stored_record::StoredRecord;

#[derive(Debug, PartialEq, Eq)]
pub struct Recovered<C> {
    state: PersistentState,
    entries: Vec<Entry<C>>,
}

impl<C> Recovered<C> {
    pub(super) fn empty() -> Self {
        Self {
            state: PersistentState::default(),
            entries: vec![],
        }
    }

    pub(super) fn apply(&mut self, record: StoredRecord<C>) -> Result<(), String> {
        match record {
            StoredRecord::State(state) => {
                self.state = state;
                Ok(())
            }
            StoredRecord::Entries { from, entries } => self.replace_entries(from, entries),
        }
    }

    pub fn state(&self) -> PersistentState {
        self.state
    }

    pub fn into_log(self) -> Log<C> {
        Log::new(self.entries)
    }

    fn replace_entries(&mut self, from: LogIndex, entries: Vec<Entry<C>>) -> Result<(), String> {
        let next = LogIndex::new(self.entries.len()).next();
        let is_reachable = LogIndex::default() < from && from <= next;
        if !is_reachable {
            return Err(format!(
                "entries start at {from}, but the log ends before {next}"
            ));
        }

        self.entries.truncate(from.previous().get());
        self.entries.extend(entries);

        Ok(())
    }
}

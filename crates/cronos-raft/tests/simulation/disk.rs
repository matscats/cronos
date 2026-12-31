use cronos_raft::log::{Entry, Log, LogIndex};
use cronos_raft::protocol::PersistentState;

use crate::simulator::Command;

#[derive(Debug, Clone, Default)]
pub struct Disk {
    pub state: PersistentState,
    entries: Vec<Entry<Command>>,
}

impl Disk {
    pub fn replace_entries(&mut self, from: LogIndex, entries: Vec<Entry<Command>>) {
        self.entries.truncate(from.previous().get());
        self.entries.extend(entries);
    }

    pub fn log(&self) -> Log<Command> {
        Log::new(self.entries.clone())
    }
}

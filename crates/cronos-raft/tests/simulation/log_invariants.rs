use std::collections::BTreeMap;

use cronos_raft::log::{Entry, Log, LogIndex, LogPosition, Payload};
use cronos_raft::protocol::{NodeId, Term};

use crate::simulator::Command;

struct CommittedEntry {
    entry: Entry<Command>,
    seen_in: Term,
}

pub struct LogInvariants {
    seed: u64,
    stored: BTreeMap<LogPosition, (LogPosition, Payload<Command>)>,
    committed: Vec<CommittedEntry>,
    delivered: BTreeMap<NodeId, LogIndex>,
}

impl LogInvariants {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            stored: BTreeMap::new(),
            committed: vec![],
            delivered: BTreeMap::new(),
        }
    }

    pub fn committed_commands(&self) -> usize {
        self.committed
            .iter()
            .filter(|committed| matches!(committed.entry.payload, Payload::Command(_)))
            .count()
    }

    pub fn last_delivered(&self, id: NodeId) -> Option<&Payload<Command>> {
        let index = self.delivered.get(&id)?.get().checked_sub(1)?;

        Some(&self.committed[index].entry.payload)
    }

    pub fn forget_deliveries(&mut self, id: NodeId) {
        self.delivered.remove(&id);
    }

    pub fn check_stored(&mut self, id: NodeId, log: &Log<Command>, from: LogIndex) {
        let mut previous = log.position_at(from.previous()).unwrap();

        for entry in log.entries_after(previous.index) {
            let position = LogPosition {
                term: entry.term,
                index: previous.index.next(),
            };
            let found = (previous, entry.payload.clone());
            let known = self.stored.entry(position).or_insert(found.clone());
            assert_eq!(
                *known, found,
                "seed {}: {id} has a different log up to {position:?}",
                self.seed
            );
            previous = position;
        }
    }

    pub fn check_delivered(
        &mut self,
        id: NodeId,
        term: Term,
        index: LogIndex,
        entry: &Entry<Command>,
    ) {
        let last = self.delivered.entry(id).or_default();
        assert_eq!(
            index,
            last.next(),
            "seed {}: {id} skipped or repeated a delivery",
            self.seed
        );
        *last = index;

        if index.get() > self.committed.len() {
            self.committed.push(CommittedEntry {
                entry: entry.clone(),
                seen_in: term,
            });
        }
        assert_eq!(
            &self.committed[index.get() - 1].entry,
            entry,
            "seed {}: {id} delivered a different entry at {index}",
            self.seed
        );
    }

    pub fn check_new_leader(&self, id: NodeId, term: Term, log: &Log<Command>) {
        for (offset, committed) in self.committed.iter().enumerate() {
            let index = LogIndex::new(offset + 1);
            let must_have = committed.seen_in < term;
            assert!(
                !must_have || log.get(index) == Some(&committed.entry),
                "seed {}: {id} leads {term} without the committed entry at {index}",
                self.seed
            );
        }
    }
}

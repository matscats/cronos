use std::collections::BTreeMap;

use cronos_raft::protocol::{Message, MessageKind, NodeId, Term};

use crate::simulator::Command;

pub struct Invariants {
    seed: u64,
    leaders: BTreeMap<Term, NodeId>,
    votes: BTreeMap<(NodeId, Term), NodeId>,
    terms: BTreeMap<NodeId, Term>,
}

impl Invariants {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            leaders: BTreeMap::new(),
            votes: BTreeMap::new(),
            terms: BTreeMap::new(),
        }
    }

    pub fn terms_with_leader(&self) -> usize {
        self.leaders.len()
    }

    pub fn check_leader(&mut self, id: NodeId, term: Term) -> bool {
        let is_new = !self.leaders.contains_key(&term);
        let leader = *self.leaders.entry(term).or_insert(id);
        assert_eq!(leader, id, "seed {}: two leaders in {term}", self.seed);

        is_new
    }

    pub fn check_sent(&mut self, from: NodeId, to: NodeId, message: &Message<Command>) {
        let Message { term, kind } = message;
        let term = *term;

        let highest = *self.terms.entry(from).or_insert(term);
        assert!(
            term >= highest,
            "seed {}: {from} went back from {highest} to {term}",
            self.seed
        );
        self.terms.insert(from, term);

        match kind {
            MessageKind::RequestVote { .. } => self.check_vote(from, from, term),
            MessageKind::VoteReply { granted: true } => self.check_vote(from, to, term),
            _ => {}
        }
    }

    fn check_vote(&mut self, voter: NodeId, candidate: NodeId, term: Term) {
        let voted = *self.votes.entry((voter, term)).or_insert(candidate);
        assert_eq!(
            voted, candidate,
            "seed {}: {voter} voted twice in {term}",
            self.seed
        );
    }
}

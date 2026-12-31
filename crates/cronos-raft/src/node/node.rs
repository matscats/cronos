use std::collections::BTreeSet;

use super::election_timer::ElectionTimer;
use super::heartbeat_timer::HeartbeatTimer;
use super::progress::Progress;
use super::role::Role;
use crate::log::{Entry, Log, LogIndex, LogPosition, Payload};
use crate::protocol::{Input, Message, MessageKind, NodeId, Output, PersistentState, Term};

#[derive(Debug)]
pub struct Node<C> {
    id: NodeId,
    peers: Vec<NodeId>,
    state: PersistentState,
    log: Log<C>,
    unsaved_from: Option<LogIndex>,
    role: Role,
    election_timer: ElectionTimer,
}

impl<C: Clone> Node<C> {
    pub fn new(
        id: NodeId,
        peers: Vec<NodeId>,
        state: PersistentState,
        log: Log<C>,
        seed: u64,
    ) -> Self {
        Self {
            id,
            peers,
            state,
            log,
            unsaved_from: None,
            role: Role::Follower,
            election_timer: ElectionTimer::new(seed),
        }
    }

    pub fn term(&self) -> Term {
        self.state.term
    }

    pub fn log(&self) -> &Log<C> {
        &self.log
    }

    pub fn is_leader(&self) -> bool {
        matches!(self.role, Role::Leader { .. })
    }

    pub fn step(&mut self, input: Input<C>) -> Vec<Output<C>> {
        let previous_state = self.state;

        let messages = match input {
            Input::Tick => self.tick(),
            Input::Received { from, message } => self.receive(from, message),
            Input::Proposed(command) => self.propose(command),
        };

        let state = (self.state != previous_state).then_some(Output::Persist(self.state));
        let entries = self.unsaved_from.take().map(|from| Output::PersistEntries {
            from,
            entries: self.log.entries_after(from.previous()).to_vec(),
        });

        state.into_iter().chain(entries).chain(messages).collect()
    }

    fn tick(&mut self) -> Vec<Output<C>> {
        if let Role::Leader {
            heartbeat_timer, ..
        } = &mut self.role
        {
            let is_due = heartbeat_timer.tick();
            return if is_due { self.replicate() } else { vec![] };
        }

        let timed_out = self.election_timer.tick();
        if timed_out {
            self.start_election()
        } else {
            vec![]
        }
    }

    fn propose(&mut self, command: C) -> Vec<Output<C>> {
        if !self.is_leader() {
            return vec![Output::Rejected(command)];
        }

        let index = self.log.append(Entry {
            term: self.state.term,
            payload: Payload::Command(command),
        });
        self.unsaved_from = Some(index);

        self.replicate()
    }

    fn receive(&mut self, from: NodeId, message: Message<C>) -> Vec<Output<C>> {
        let Message { term, kind } = message;

        if term < self.state.term {
            return self.refuse_old_message(from, kind);
        }
        if term > self.state.term {
            self.enter_term(term);
        }

        match kind {
            MessageKind::RequestVote => vec![self.answer_vote_request(from)],
            MessageKind::VoteReply { granted } => self.count_vote(from, granted),
            MessageKind::AppendEntries { previous, entries } => {
                vec![self.store_entries(from, previous, entries)]
            }
            MessageKind::AppendAccepted { matched } => {
                self.accept_progress(from, matched);
                vec![]
            }
            MessageKind::AppendRejected { last_index } => self.step_back(from, last_index),
        }
    }

    fn refuse_old_message(&self, from: NodeId, kind: MessageKind<C>) -> Vec<Output<C>> {
        match kind {
            MessageKind::RequestVote => {
                vec![self.send(from, MessageKind::VoteReply { granted: false })]
            }
            MessageKind::AppendEntries { .. } => vec![self.reject_entries(from)],
            _ => vec![],
        }
    }

    fn enter_term(&mut self, term: Term) {
        self.state = PersistentState {
            term,
            voted_for: None,
        };
        self.role = Role::Follower;
    }

    fn start_election(&mut self) -> Vec<Output<C>> {
        self.election_timer.reset();
        self.state = PersistentState {
            term: self.state.term.next(),
            voted_for: Some(self.id),
        };
        self.role = Role::Candidate {
            votes: BTreeSet::from([self.id]),
        };

        if self.has_majority() {
            return self.lead();
        }

        self.peers
            .iter()
            .map(|peer| self.send(*peer, MessageKind::RequestVote))
            .collect()
    }

    fn answer_vote_request(&mut self, candidate: NodeId) -> Output<C> {
        let granted = self.state.voted_for.is_none_or(|voted| voted == candidate);

        if granted {
            self.state.voted_for = Some(candidate);
            self.election_timer.reset();
        }

        self.send(candidate, MessageKind::VoteReply { granted })
    }

    fn count_vote(&mut self, voter: NodeId, granted: bool) -> Vec<Output<C>> {
        let Role::Candidate { votes } = &mut self.role else {
            return vec![];
        };

        if granted {
            votes.insert(voter);
        }

        if !self.has_majority() {
            return vec![];
        }

        self.lead()
    }

    fn has_majority(&self) -> bool {
        let cluster_size = self.peers.len() + 1;

        matches!(&self.role, Role::Candidate { votes } if votes.len() > cluster_size / 2)
    }

    fn lead(&mut self) -> Vec<Output<C>> {
        let last_index = self.log.last_index();
        self.role = Role::Leader {
            heartbeat_timer: HeartbeatTimer::new(),
            followers: self
                .peers
                .iter()
                .map(|peer| (*peer, Progress::new(last_index)))
                .collect(),
        };

        self.replicate()
    }

    fn replicate(&mut self) -> Vec<Output<C>> {
        let Role::Leader {
            heartbeat_timer, ..
        } = &mut self.role
        else {
            return vec![];
        };
        heartbeat_timer.reset();

        self.peers
            .iter()
            .filter_map(|peer| self.send_entries(*peer))
            .collect()
    }

    fn send_entries(&self, follower: NodeId) -> Option<Output<C>> {
        let Role::Leader { followers, .. } = &self.role else {
            return None;
        };
        let previous = self.log.position_at(followers.get(&follower)?.previous())?;
        let entries = self.log.entries_after(previous.index).to_vec();

        Some(self.send(follower, MessageKind::AppendEntries { previous, entries }))
    }

    fn store_entries(
        &mut self,
        leader: NodeId,
        previous: LogPosition,
        entries: Vec<Entry<C>>,
    ) -> Output<C> {
        assert!(!self.is_leader(), "two leaders in {}", self.state.term);
        self.role = Role::Follower;
        self.election_timer.reset();

        if !self.log.contains(previous) {
            return self.reject_entries(leader);
        }

        let matched = LogIndex::new(previous.index.get() + entries.len());
        self.unsaved_from = self.log.merge(previous, entries);

        self.send(leader, MessageKind::AppendAccepted { matched })
    }

    fn reject_entries(&self, leader: NodeId) -> Output<C> {
        let last_index = self.log.last_index();

        self.send(leader, MessageKind::AppendRejected { last_index })
    }

    fn accept_progress(&mut self, follower: NodeId, matched: LogIndex) {
        if let Some(progress) = self.progress_of(follower) {
            progress.accept(matched);
        }
    }

    fn step_back(&mut self, follower: NodeId, last_index: LogIndex) -> Vec<Output<C>> {
        if let Some(progress) = self.progress_of(follower) {
            progress.step_back(last_index);
        }

        self.send_entries(follower).into_iter().collect()
    }

    fn progress_of(&mut self, follower: NodeId) -> Option<&mut Progress> {
        let Role::Leader { followers, .. } = &mut self.role else {
            return None;
        };

        followers.get_mut(&follower)
    }

    fn send(&self, to: NodeId, kind: MessageKind<C>) -> Output<C> {
        let message = Message {
            term: self.state.term,
            kind,
        };

        Output::Send { to, message }
    }
}

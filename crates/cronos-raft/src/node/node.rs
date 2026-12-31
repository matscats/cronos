use std::collections::BTreeSet;

use super::election_timer::ElectionTimer;
use super::heartbeat_timer::HeartbeatTimer;
use super::node_config::NodeConfig;
use super::progress::Progress;
use super::role::Role;
use crate::log::{Entry, Log, LogIndex, LogPosition, Payload};
use crate::protocol::{Input, Message, MessageKind, NodeId, Output, PersistentState, Term};

#[derive(Debug)]
pub struct Node<C> {
    config: NodeConfig,
    state: PersistentState,
    log: Log<C>,
    unsaved_from: Option<LogIndex>,
    commit_index: LogIndex,
    role: Role,
    election_timer: ElectionTimer,
}

impl<C: Clone> Node<C> {
    pub fn new(config: NodeConfig, state: PersistentState, log: Log<C>) -> Self {
        assert!(
            config.max_entries_per_message > 0,
            "a message must fit at least one entry"
        );

        Self {
            election_timer: ElectionTimer::new(config.seed),
            config,
            state,
            log,
            unsaved_from: None,
            commit_index: LogIndex::default(),
            role: Role::Follower,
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
        let previous_commit = self.commit_index;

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

        state
            .into_iter()
            .chain(entries)
            .chain(messages)
            .chain(self.committed_after(previous_commit))
            .collect()
    }

    fn committed_after(&self, previous_commit: LogIndex) -> Vec<Output<C>> {
        let count = self.commit_index.get() - previous_commit.get();

        self.log
            .entries_after(previous_commit)
            .iter()
            .take(count)
            .enumerate()
            .map(|(offset, entry)| Output::Committed {
                index: LogIndex::new(previous_commit.get() + offset + 1),
                payload: entry.payload.clone(),
            })
            .collect()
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

        self.append(Payload::Command(command));

        self.replicate()
    }

    fn append(&mut self, payload: Payload<C>) {
        let term = self.state.term;
        self.unsaved_from = Some(self.log.append(Entry { term, payload }));

        self.advance_commit();
    }

    fn advance_commit(&mut self) {
        let Role::Leader { followers, .. } = &self.role else {
            return;
        };

        let mut stored: Vec<LogIndex> = followers
            .values()
            .map(Progress::matched)
            .chain([self.log.last_index()])
            .collect();
        stored.sort();
        let in_majority = stored[(stored.len() - 1) / 2];

        let is_from_this_term = self
            .log
            .get(in_majority)
            .is_some_and(|entry| entry.term == self.state.term);

        if is_from_this_term {
            self.commit_index = self.commit_index.max(in_majority);
        }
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
            MessageKind::RequestVote { last_entry } => {
                vec![self.answer_vote_request(from, last_entry)]
            }
            MessageKind::VoteReply { granted } => self.count_vote(from, granted),
            MessageKind::AppendEntries {
                previous,
                entries,
                commit_index,
            } => vec![self.store_entries(from, previous, entries, commit_index)],
            MessageKind::AppendAccepted { matched } => self.accept_progress(from, matched),
            MessageKind::AppendRejected { last_index } => self.step_back(from, last_index),
        }
    }

    fn refuse_old_message(&self, from: NodeId, kind: MessageKind<C>) -> Vec<Output<C>> {
        match kind {
            MessageKind::RequestVote { .. } => {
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
            voted_for: Some(self.config.id),
        };
        self.role = Role::Candidate {
            votes: BTreeSet::from([self.config.id]),
        };

        if self.has_majority() {
            return self.lead();
        }

        let last_entry = self.log.last_position();

        self.config
            .peers
            .iter()
            .map(|peer| self.send(*peer, MessageKind::RequestVote { last_entry }))
            .collect()
    }

    fn answer_vote_request(&mut self, candidate: NodeId, last_entry: LogPosition) -> Output<C> {
        let is_free = self.state.voted_for.is_none_or(|voted| voted == candidate);
        let granted = is_free && last_entry >= self.log.last_position();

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
        let cluster_size = self.config.peers.len() + 1;

        matches!(&self.role, Role::Candidate { votes } if votes.len() > cluster_size / 2)
    }

    fn lead(&mut self) -> Vec<Output<C>> {
        let last_index = self.log.last_index();
        self.role = Role::Leader {
            heartbeat_timer: HeartbeatTimer::new(),
            followers: self
                .config
                .peers
                .iter()
                .map(|peer| (*peer, Progress::new(last_index)))
                .collect(),
        };
        self.append(Payload::Noop);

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

        self.config
            .peers
            .iter()
            .filter_map(|peer| self.send_entries(*peer))
            .collect()
    }

    fn send_entries(&self, follower: NodeId) -> Option<Output<C>> {
        let Role::Leader { followers, .. } = &self.role else {
            return None;
        };
        let previous = self.log.position_at(followers.get(&follower)?.previous())?;
        let entries = self
            .log
            .entries_after(previous.index)
            .iter()
            .take(self.config.max_entries_per_message)
            .cloned()
            .collect();
        let commit_index = self.commit_index;

        Some(self.send(
            follower,
            MessageKind::AppendEntries {
                previous,
                entries,
                commit_index,
            },
        ))
    }

    fn store_entries(
        &mut self,
        leader: NodeId,
        previous: LogPosition,
        entries: Vec<Entry<C>>,
        leader_commit: LogIndex,
    ) -> Output<C> {
        assert!(!self.is_leader(), "two leaders in {}", self.state.term);
        self.role = Role::Follower;
        self.election_timer.reset();

        if !self.log.contains(previous) {
            return self.reject_entries(leader);
        }

        let matched = LogIndex::new(previous.index.get() + entries.len());
        self.unsaved_from = self.log.merge(previous, entries);
        assert!(
            self.unsaved_from
                .is_none_or(|from| from > self.commit_index),
            "a committed entry was replaced"
        );
        self.commit_index = self.commit_index.max(leader_commit.min(matched));

        self.send(leader, MessageKind::AppendAccepted { matched })
    }

    fn reject_entries(&self, leader: NodeId) -> Output<C> {
        let last_index = self.log.last_index();

        self.send(leader, MessageKind::AppendRejected { last_index })
    }

    fn accept_progress(&mut self, follower: NodeId, matched: LogIndex) -> Vec<Output<C>> {
        let Some(progress) = self.progress_of(follower) else {
            return vec![];
        };
        let advanced = progress.accept(matched);

        self.advance_commit();

        let is_behind = matched < self.log.last_index();
        if !advanced || !is_behind {
            return vec![];
        }

        self.send_entries(follower).into_iter().collect()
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

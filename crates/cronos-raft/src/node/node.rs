use std::collections::BTreeSet;

use super::election_timer::ElectionTimer;
use super::heartbeat_timer::HeartbeatTimer;
use super::role::Role;
use crate::protocol::{Input, Message, MessageKind, NodeId, Output, PersistentState, Term};

#[derive(Debug)]
pub struct Node {
    id: NodeId,
    peers: Vec<NodeId>,
    state: PersistentState,
    role: Role,
    election_timer: ElectionTimer,
}

impl Node {
    pub fn new(id: NodeId, peers: Vec<NodeId>, state: PersistentState, seed: u64) -> Self {
        Self {
            id,
            peers,
            state,
            role: Role::Follower,
            election_timer: ElectionTimer::new(seed),
        }
    }

    pub fn term(&self) -> Term {
        self.state.term
    }

    pub fn is_leader(&self) -> bool {
        matches!(self.role, Role::Leader { .. })
    }

    pub fn step(&mut self, input: Input) -> Vec<Output> {
        let previous_state = self.state;

        let messages = match input {
            Input::Tick => self.tick(),
            Input::Received { from, message } => self.receive(from, message),
        };

        let persist = (self.state != previous_state).then_some(Output::Persist(self.state));

        persist.into_iter().chain(messages).collect()
    }

    fn tick(&mut self) -> Vec<Output> {
        if let Role::Leader { heartbeat_timer } = &mut self.role {
            let is_due = heartbeat_timer.tick();
            return if is_due { self.lead() } else { vec![] };
        }

        let timed_out = self.election_timer.tick();
        if timed_out {
            self.start_election()
        } else {
            vec![]
        }
    }

    fn receive(&mut self, from: NodeId, message: Message) -> Vec<Output> {
        if message.term > self.state.term {
            self.enter_term(message.term);
        }

        match message.kind {
            MessageKind::RequestVote => vec![self.answer_vote_request(from, message.term)],
            MessageKind::VoteReply { granted } => self.count_vote(from, message.term, granted),
            MessageKind::Heartbeat => vec![self.answer_heartbeat(from, message.term)],
            MessageKind::HeartbeatReply => vec![],
        }
    }

    fn start_election(&mut self) -> Vec<Output> {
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

        self.broadcast(MessageKind::RequestVote)
    }

    fn enter_term(&mut self, term: Term) {
        self.state = PersistentState {
            term,
            voted_for: None,
        };
        self.role = Role::Follower;
    }

    fn answer_vote_request(&mut self, candidate: NodeId, term: Term) -> Output {
        let is_free = self.state.voted_for.is_none_or(|voted| voted == candidate);
        let granted = term == self.state.term && is_free;

        if granted {
            self.state.voted_for = Some(candidate);
            self.election_timer.reset();
        }

        self.send(candidate, MessageKind::VoteReply { granted })
    }

    fn count_vote(&mut self, voter: NodeId, term: Term, granted: bool) -> Vec<Output> {
        if !granted || term != self.state.term {
            return vec![];
        }

        let Role::Candidate { votes } = &mut self.role else {
            return vec![];
        };
        votes.insert(voter);

        if !self.has_majority() {
            return vec![];
        }

        self.lead()
    }

    fn has_majority(&self) -> bool {
        let cluster_size = self.peers.len() + 1;

        matches!(&self.role, Role::Candidate { votes } if votes.len() > cluster_size / 2)
    }

    fn lead(&mut self) -> Vec<Output> {
        self.role = Role::Leader {
            heartbeat_timer: HeartbeatTimer::new(),
        };

        self.broadcast(MessageKind::Heartbeat)
    }

    fn answer_heartbeat(&mut self, leader: NodeId, term: Term) -> Output {
        if term == self.state.term {
            assert!(!self.is_leader(), "two leaders in {term}");
            self.role = Role::Follower;
            self.election_timer.reset();
        }

        self.send(leader, MessageKind::HeartbeatReply)
    }

    fn broadcast(&self, kind: MessageKind) -> Vec<Output> {
        self.peers
            .iter()
            .map(|peer| self.send(*peer, kind))
            .collect()
    }

    fn send(&self, to: NodeId, kind: MessageKind) -> Output {
        let message = Message {
            term: self.state.term,
            kind,
        };

        Output::Send { to, message }
    }
}

#[cfg(test)]
mod tests {
    use super::super::election_timer::TIMEOUT_TICKS;
    use super::super::heartbeat_timer::HEARTBEAT_TICKS;
    use super::*;

    const GRANTED: MessageKind = MessageKind::VoteReply { granted: true };
    const DENIED: MessageKind = MessageKind::VoteReply { granted: false };

    fn id(id: u64) -> NodeId {
        NodeId::new(id)
    }

    fn term(number: usize) -> Term {
        (0..number).fold(Term::default(), |term, _| term.next())
    }

    fn state(number: usize, voted_for: Option<u64>) -> PersistentState {
        PersistentState {
            term: term(number),
            voted_for: voted_for.map(id),
        }
    }

    fn node_in_cluster_of(size: u64) -> Node {
        let peers = (2..=size).map(id).collect();
        Node::new(id(1), peers, PersistentState::default(), 1)
    }

    fn candidate_in_cluster_of(size: u64) -> Node {
        let mut node = node_in_cluster_of(size);
        wait_for_election(&mut node);
        node
    }

    fn wait_for_election(node: &mut Node) -> Vec<Output> {
        (0..TIMEOUT_TICKS.end)
            .map(|_| node.step(Input::Tick))
            .find(|outputs| !outputs.is_empty())
            .unwrap()
    }

    fn receive(node: &mut Node, from: u64, number: usize, kind: MessageKind) -> Vec<Output> {
        let message = Message {
            term: term(number),
            kind,
        };
        node.step(Input::Received {
            from: id(from),
            message,
        })
    }

    fn send(to: u64, number: usize, kind: MessageKind) -> Output {
        let message = Message {
            term: term(number),
            kind,
        };
        Output::Send {
            to: id(to),
            message,
        }
    }

    #[test]
    fn asks_for_votes_after_a_timeout() {
        let mut node = node_in_cluster_of(3);

        assert_eq!(
            wait_for_election(&mut node),
            [
                Output::Persist(state(1, Some(1))),
                send(2, 1, MessageKind::RequestVote),
                send(3, 1, MessageKind::RequestVote),
            ]
        );
        assert!(!node.is_leader());
    }

    #[test]
    fn a_majority_of_votes_elects_the_leader() {
        let mut node = candidate_in_cluster_of(3);
        receive(&mut node, 2, 1, GRANTED);

        assert!(node.is_leader());
        assert_eq!(node.term(), term(1));
    }

    #[test]
    fn repeated_denied_and_old_votes_do_not_count() {
        let mut node = candidate_in_cluster_of(5);
        wait_for_election(&mut node);

        receive(&mut node, 2, 2, GRANTED);
        receive(&mut node, 2, 2, GRANTED);
        receive(&mut node, 3, 2, DENIED);
        receive(&mut node, 4, 1, GRANTED);
        assert!(!node.is_leader());

        receive(&mut node, 5, 2, GRANTED);
        assert!(node.is_leader());
    }

    #[test]
    fn starts_a_new_term_when_nobody_wins() {
        let mut node = candidate_in_cluster_of(3);
        let outputs = wait_for_election(&mut node);

        assert_eq!(outputs[0], Output::Persist(state(2, Some(1))));
    }

    #[test]
    fn a_single_node_elects_itself() {
        assert!(candidate_in_cluster_of(1).is_leader());
    }

    #[test]
    fn votes_once_per_term() {
        let mut node = node_in_cluster_of(3);

        assert_eq!(
            receive(&mut node, 2, 1, MessageKind::RequestVote),
            [Output::Persist(state(1, Some(2))), send(2, 1, GRANTED)]
        );
        assert_eq!(
            receive(&mut node, 3, 1, MessageKind::RequestVote),
            [send(3, 1, DENIED)]
        );
        assert_eq!(
            receive(&mut node, 2, 1, MessageKind::RequestVote),
            [send(2, 1, GRANTED)]
        );
        assert_eq!(
            receive(&mut node, 3, 2, MessageKind::RequestVote),
            [Output::Persist(state(2, Some(3))), send(3, 2, GRANTED)]
        );
    }

    #[test]
    fn remembers_its_vote_after_a_restart() {
        let mut node = Node::new(id(1), vec![id(2), id(3)], state(1, Some(2)), 1);

        assert_eq!(
            receive(&mut node, 3, 1, MessageKind::RequestVote),
            [send(3, 1, DENIED)]
        );
    }

    #[test]
    fn answers_an_old_request_with_the_current_term() {
        let mut node = Node::new(id(1), vec![id(2), id(3)], state(5, None), 1);

        assert_eq!(
            receive(&mut node, 2, 4, MessageKind::RequestVote),
            [send(2, 5, DENIED)]
        );
    }

    #[test]
    fn a_leader_steps_down_when_it_sees_a_higher_term() {
        let mut node = candidate_in_cluster_of(3);
        receive(&mut node, 2, 1, GRANTED);

        assert_eq!(
            receive(&mut node, 3, 2, DENIED),
            [Output::Persist(state(2, None))]
        );
        assert!(!node.is_leader());
    }

    fn leader_in_cluster_of_three() -> Node {
        let mut node = candidate_in_cluster_of(3);
        receive(&mut node, 2, 1, GRANTED);
        node
    }

    #[test]
    fn a_new_leader_announces_itself_and_repeats() {
        let mut node = candidate_in_cluster_of(3);
        let heartbeats = [
            send(2, 1, MessageKind::Heartbeat),
            send(3, 1, MessageKind::Heartbeat),
        ];

        assert_eq!(receive(&mut node, 2, 1, GRANTED), heartbeats);
        for _ in 0..3 {
            for _ in 1..HEARTBEAT_TICKS {
                assert_eq!(node.step(Input::Tick), []);
            }
            assert_eq!(node.step(Input::Tick), heartbeats);
        }
    }

    #[test]
    fn heartbeats_prevent_an_election() {
        let mut node = node_in_cluster_of(3);
        receive(&mut node, 2, 1, MessageKind::Heartbeat);

        for _ in 0..100 {
            for _ in 0..HEARTBEAT_TICKS {
                assert_eq!(node.step(Input::Tick), []);
            }
            assert_eq!(
                receive(&mut node, 2, 1, MessageKind::Heartbeat),
                [send(2, 1, MessageKind::HeartbeatReply)]
            );
        }
    }

    #[test]
    fn a_candidate_follows_the_leader_of_its_term() {
        let mut node = candidate_in_cluster_of(3);
        receive(&mut node, 2, 1, MessageKind::Heartbeat);
        receive(&mut node, 3, 1, GRANTED);

        assert!(!node.is_leader());
    }

    #[test]
    fn old_heartbeats_do_not_prevent_an_election() {
        let mut node = Node::new(id(1), vec![id(2), id(3)], state(5, None), 1);
        let started_election = (0..TIMEOUT_TICKS.end).any(|_| {
            assert_eq!(
                receive(&mut node, 2, 4, MessageKind::Heartbeat),
                [send(2, 5, MessageKind::HeartbeatReply)]
            );
            !node.step(Input::Tick).is_empty()
        });

        assert!(started_election);
    }

    #[test]
    fn an_old_leader_steps_down_when_answered_with_a_higher_term() {
        let mut node = leader_in_cluster_of_three();
        receive(&mut node, 2, 2, MessageKind::HeartbeatReply);

        assert!(!node.is_leader());
        assert_eq!(node.term(), term(2));
    }
}

use crate::log::{Entry, Log, LogIndex, LogPosition, Payload};
use crate::node::election_timer::TIMEOUT_TICKS;
use crate::node::{Node, NodeConfig};
use crate::protocol::{Input, Message, MessageKind, NodeId, Output, PersistentState, Term};

pub type Command = &'static str;

pub const GRANTED: MessageKind<Command> = MessageKind::VoteReply { granted: true };
pub const DENIED: MessageKind<Command> = MessageKind::VoteReply { granted: false };

pub fn id(id: u64) -> NodeId {
    NodeId::new(id)
}

pub fn term(number: usize) -> Term {
    (0..number).fold(Term::default(), |term, _| term.next())
}

pub fn position(number: usize, index: usize) -> LogPosition {
    LogPosition {
        term: term(number),
        index: LogIndex::new(index),
    }
}

pub fn entry(number: usize, command: Command) -> Entry<Command> {
    Entry {
        term: term(number),
        payload: Payload::Command(command),
    }
}

pub fn entries(terms: &[usize]) -> Vec<Entry<Command>> {
    terms
        .iter()
        .map(|number| entry(*number, "command"))
        .collect()
}

pub fn state(number: usize, voted_for: Option<u64>) -> PersistentState {
    PersistentState {
        term: term(number),
        voted_for: voted_for.map(id),
    }
}

pub fn noop(number: usize) -> Entry<Command> {
    Entry {
        term: term(number),
        payload: Payload::Noop,
    }
}

pub fn request_vote(last_entry: LogPosition) -> MessageKind<Command> {
    MessageKind::RequestVote { last_entry }
}

pub fn append(
    previous: LogPosition,
    entries: Vec<Entry<Command>>,
    commit_index: usize,
) -> MessageKind<Command> {
    MessageKind::AppendEntries {
        previous,
        entries,
        commit_index: LogIndex::new(commit_index),
    }
}

pub fn committed(index: usize, payload: Payload<Command>) -> Output<Command> {
    Output::Committed {
        index: LogIndex::new(index),
        payload,
    }
}

pub fn heartbeat() -> MessageKind<Command> {
    append(LogPosition::default(), vec![], 0)
}

pub fn accepted(matched: usize) -> MessageKind<Command> {
    MessageKind::AppendAccepted {
        matched: LogIndex::new(matched),
    }
}

pub fn rejected(last_index: usize) -> MessageKind<Command> {
    MessageKind::AppendRejected {
        last_index: LogIndex::new(last_index),
    }
}

pub fn config(number: u64, cluster_size: u64) -> NodeConfig {
    NodeConfig {
        id: id(number),
        peers: (1..=cluster_size)
            .filter(|peer| *peer != number)
            .map(id)
            .collect(),
        max_entries_per_message: 100,
        seed: number,
    }
}

pub fn node_in_cluster_of(size: u64) -> Node<Command> {
    Node::new(
        config(1, size),
        PersistentState::default(),
        Log::new(vec![]),
    )
}

pub fn restarted_node(state: PersistentState, terms: &[usize]) -> Node<Command> {
    Node::new(config(1, 3), state, Log::new(entries(terms)))
}

pub fn candidate_in_cluster_of(size: u64) -> Node<Command> {
    let mut node = node_in_cluster_of(size);
    wait_for_election(&mut node);
    node
}

pub fn leader_in_cluster_of_three() -> Node<Command> {
    let mut node = candidate_in_cluster_of(3);
    receive(&mut node, 2, 1, GRANTED);
    node
}

pub fn wait_for_election(node: &mut Node<Command>) -> Vec<Output<Command>> {
    (0..TIMEOUT_TICKS.end)
        .map(|_| node.step(Input::Tick))
        .find(|outputs| !outputs.is_empty())
        .unwrap()
}

pub fn receive(
    node: &mut Node<Command>,
    from: u64,
    number: usize,
    kind: MessageKind<Command>,
) -> Vec<Output<Command>> {
    let message = Message {
        term: term(number),
        kind,
    };
    node.step(Input::Received {
        from: id(from),
        message,
    })
}

pub fn send(to: u64, number: usize, kind: MessageKind<Command>) -> Output<Command> {
    let message = Message {
        term: term(number),
        kind,
    };
    Output::Send {
        to: id(to),
        message,
    }
}

pub fn persist_entries(from: usize, entries: Vec<Entry<Command>>) -> Output<Command> {
    Output::PersistEntries {
        from: LogIndex::new(from),
        entries,
    }
}

pub fn commits(outputs: &[Output<Command>]) -> Vec<LogIndex> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::Committed { index, .. } => Some(*index),
            _ => None,
        })
        .collect()
}

use super::Term;
use crate::log::{Entry, LogIndex, LogPosition};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message<C> {
    pub term: Term,
    pub kind: MessageKind<C>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageKind<C> {
    RequestVote {
        last_entry: LogPosition,
    },
    VoteReply {
        granted: bool,
    },
    AppendEntries {
        previous: LogPosition,
        entries: Vec<Entry<C>>,
        commit_index: LogIndex,
    },
    AppendAccepted {
        matched: LogIndex,
    },
    AppendRejected {
        last_index: LogIndex,
    },
}

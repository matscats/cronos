use super::Term;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Message {
    pub term: Term,
    pub kind: MessageKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    RequestVote,
    VoteReply { granted: bool },
    Heartbeat,
    HeartbeatReply,
}

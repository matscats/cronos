use std::collections::BTreeSet;

use crate::protocol::NodeId;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Role {
    Follower,
    Candidate { votes: BTreeSet<NodeId> },
    Leader,
}

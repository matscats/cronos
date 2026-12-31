use std::collections::BTreeSet;

use super::heartbeat_timer::HeartbeatTimer;
use crate::protocol::NodeId;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Role {
    Follower,
    Candidate { votes: BTreeSet<NodeId> },
    Leader { heartbeat_timer: HeartbeatTimer },
}

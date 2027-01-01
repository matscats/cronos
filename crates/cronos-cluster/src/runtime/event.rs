use cronos_raft::log::LogIndex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClusterEvent<C> {
    Committed { index: LogIndex, command: C },
    Rejected(C),
    BecameLeader,
    LostLeadership,
}

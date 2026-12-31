use crate::protocol::NodeId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeConfig {
    pub id: NodeId,
    pub peers: Vec<NodeId>,
    pub max_entries_per_message: usize,
    pub seed: u64,
}

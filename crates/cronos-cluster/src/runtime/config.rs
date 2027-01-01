use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;

use cronos_raft::protocol::NodeId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterConfig {
    pub id: NodeId,
    pub peers: BTreeMap<NodeId, SocketAddr>,
    pub directory: PathBuf,
}

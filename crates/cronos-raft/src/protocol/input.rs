use super::{Message, NodeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Tick,
    Received { from: NodeId, message: Message },
}

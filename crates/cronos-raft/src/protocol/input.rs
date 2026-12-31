use super::{Message, NodeId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input<C> {
    Tick,
    Received { from: NodeId, message: Message<C> },
    Proposed(C),
}

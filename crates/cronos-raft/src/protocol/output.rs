use super::{Message, NodeId, PersistentState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Persist(PersistentState),
    Send { to: NodeId, message: Message },
}

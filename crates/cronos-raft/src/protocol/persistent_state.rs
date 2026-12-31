use super::{NodeId, Term};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PersistentState {
    pub term: Term,
    pub voted_for: Option<NodeId>,
}

use super::{Message, NodeId, PersistentState};
use crate::log::{Entry, LogIndex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output<C> {
    Persist(PersistentState),
    PersistEntries {
        from: LogIndex,
        entries: Vec<Entry<C>>,
    },
    Send {
        to: NodeId,
        message: Message<C>,
    },
    Rejected(C),
}

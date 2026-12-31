use super::{Message, NodeId, PersistentState};
use crate::log::{Entry, LogIndex, Payload};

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
    Committed {
        index: LogIndex,
        payload: Payload<C>,
    },
    Rejected(C),
}

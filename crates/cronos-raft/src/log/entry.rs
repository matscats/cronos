use crate::protocol::Term;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry<C> {
    pub term: Term,
    pub payload: Payload<C>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payload<C> {
    Noop,
    Command(C),
}

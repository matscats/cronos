use super::LogIndex;
use crate::protocol::Term;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct LogPosition {
    pub term: Term,
    pub index: LogIndex,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_higher_term_wins_over_a_longer_log() {
        let first_term = Term::default().next();
        let position = |term, index| LogPosition {
            term,
            index: LogIndex::new(index),
        };

        assert!(position(first_term.next(), 1) > position(first_term, 9));
        assert!(position(first_term, 9) > position(first_term, 8));
        assert!(position(first_term, 1) > LogPosition::default());
    }
}

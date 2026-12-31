use super::{Entry, LogIndex, LogPosition};
use crate::protocol::Term;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Log<C> {
    entries: Vec<Entry<C>>,
}

impl<C> Log<C> {
    pub fn new(entries: Vec<Entry<C>>) -> Self {
        Self { entries }
    }

    pub fn last_index(&self) -> LogIndex {
        LogIndex::new(self.entries.len())
    }

    pub fn last_position(&self) -> LogPosition {
        LogPosition {
            term: self
                .entries
                .last()
                .map_or(Term::default(), |entry| entry.term),
            index: self.last_index(),
        }
    }

    pub fn position_at(&self, index: LogIndex) -> Option<LogPosition> {
        if index == LogIndex::default() {
            return Some(LogPosition::default());
        }

        self.get(index).map(|entry| LogPosition {
            term: entry.term,
            index,
        })
    }

    pub fn contains(&self, position: LogPosition) -> bool {
        self.position_at(position.index) == Some(position)
    }

    pub fn get(&self, index: LogIndex) -> Option<&Entry<C>> {
        self.entries.get(index.get().checked_sub(1)?)
    }

    pub fn entries_after(&self, index: LogIndex) -> &[Entry<C>] {
        self.entries.get(index.get()..).unwrap_or_default()
    }

    pub fn append(&mut self, entry: Entry<C>) -> LogIndex {
        self.entries.push(entry);
        self.last_index()
    }

    pub fn merge(&mut self, previous: LogPosition, entries: Vec<Entry<C>>) -> Option<LogIndex> {
        assert!(
            self.contains(previous),
            "the log does not match at {}",
            previous.index
        );

        let already_stored = self
            .entries_after(previous.index)
            .iter()
            .zip(&entries)
            .take_while(|(stored, received)| stored.term == received.term)
            .count();

        if already_stored == entries.len() {
            return None;
        }

        let kept = previous.index.get() + already_stored;

        self.entries.truncate(kept);
        self.entries
            .extend(entries.into_iter().skip(already_stored));

        Some(LogIndex::new(kept).next())
    }
}

#[cfg(test)]
mod tests {
    use super::super::Payload;
    use super::*;

    fn term(number: usize) -> Term {
        (0..number).fold(Term::default(), |term, _| term.next())
    }

    fn entries(terms: &[usize]) -> Vec<Entry<&'static str>> {
        terms
            .iter()
            .map(|number| Entry {
                term: term(*number),
                payload: Payload::Command("command"),
            })
            .collect()
    }

    fn log(terms: &[usize]) -> Log<&'static str> {
        Log::new(entries(terms))
    }

    fn position(number: usize, index: usize) -> LogPosition {
        LogPosition {
            term: term(number),
            index: LogIndex::new(index),
        }
    }

    #[test]
    fn an_empty_log_ends_before_the_first_index() {
        let log = log(&[]);

        assert_eq!(log.last_position(), LogPosition::default());
        assert!(log.contains(LogPosition::default()));
        assert_eq!(log.get(LogIndex::default()), None);
        assert_eq!(log.entries_after(LogIndex::new(5)), []);
    }

    #[test]
    fn indexes_start_at_one() {
        let mut log = log(&[]);

        assert_eq!(log.append(entries(&[1]).remove(0)), LogIndex::new(1));
        assert_eq!(log.append(entries(&[2]).remove(0)), LogIndex::new(2));
        assert_eq!(log.last_position(), position(2, 2));
        assert_eq!(log.entries_after(LogIndex::new(1)), entries(&[2]));
    }

    #[test]
    fn contains_only_positions_with_the_same_term() {
        let log = log(&[1, 1, 2]);

        assert!(log.contains(position(1, 2)));
        assert!(!log.contains(position(2, 2)));
        assert!(!log.contains(position(2, 4)));
    }

    #[test]
    fn merging_changes_only_what_differs() {
        for (stored, previous, received, expected, changed_from) in [
            (
                &[1, 1][..],
                position(1, 2),
                &[2, 2][..],
                &[1, 1, 2, 2][..],
                Some(3),
            ),
            (&[1, 1, 2, 2], position(1, 2), &[3], &[1, 1, 3], Some(3)),
            (&[1, 1, 2], position(1, 1), &[1, 3], &[1, 1, 3], Some(3)),
            (&[1, 1, 2, 2], position(1, 1), &[1, 2], &[1, 1, 2, 2], None),
            (&[1, 1], position(1, 1), &[], &[1, 1], None),
            (&[], LogPosition::default(), &[1], &[1], Some(1)),
        ] {
            let mut merged = log(stored);
            let changed = merged.merge(previous, entries(received));

            assert_eq!(merged, log(expected), "{received:?} into {stored:?}");
            assert_eq!(changed, changed_from.map(LogIndex::new));
        }
    }

    #[test]
    #[should_panic(expected = "the log does not match at index 2")]
    fn merging_after_an_unknown_position_is_a_bug() {
        log(&[1, 1]).merge(position(2, 2), entries(&[2]));
    }
}

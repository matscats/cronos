use crate::log::LogIndex;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Progress {
    matched: LogIndex,
    previous: LogIndex,
}

impl Progress {
    pub(super) fn new(leader_last_index: LogIndex) -> Self {
        Self {
            matched: LogIndex::default(),
            previous: leader_last_index,
        }
    }

    pub(super) fn matched(&self) -> LogIndex {
        self.matched
    }

    pub(super) fn previous(&self) -> LogIndex {
        self.previous
    }

    pub(super) fn accept(&mut self, matched: LogIndex) -> bool {
        let advanced = matched > self.matched;
        self.matched = self.matched.max(matched);
        self.previous = self.previous.max(self.matched);

        advanced
    }

    pub(super) fn step_back(&mut self, follower_last_index: LogIndex) {
        self.previous = self
            .previous
            .previous()
            .min(follower_last_index)
            .max(self.matched);
    }
}

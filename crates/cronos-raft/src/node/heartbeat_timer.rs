pub(super) const HEARTBEAT_TICKS: u32 = 3;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct HeartbeatTimer {
    remaining: u32,
}

impl HeartbeatTimer {
    pub(super) fn new() -> Self {
        Self {
            remaining: HEARTBEAT_TICKS,
        }
    }

    pub(super) fn reset(&mut self) {
        self.remaining = HEARTBEAT_TICKS;
    }

    pub(super) fn tick(&mut self) -> bool {
        self.remaining = self.remaining.saturating_sub(1);
        self.remaining == 0
    }
}

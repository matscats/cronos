use std::collections::BTreeMap;

use cronos_raft::protocol::{Message, NodeId};

const DELAY_TICKS: u64 = 1;

#[derive(Debug, Clone, Copy)]
pub struct Packet {
    pub from: NodeId,
    pub to: NodeId,
    pub message: Message,
}

#[derive(Default)]
pub struct Network {
    in_transit: BTreeMap<(u64, u64), Packet>,
    sent: u64,
}

impl Network {
    pub fn send(&mut self, packet: Packet, now: u64) {
        self.in_transit
            .insert((now + DELAY_TICKS, self.sent), packet);
        self.sent += 1;
    }

    pub fn next_delivery(&mut self, now: u64) -> Option<Packet> {
        let entry = self.in_transit.first_entry()?;
        let (deliver_at, _) = *entry.key();

        (deliver_at <= now).then(|| entry.remove())
    }
}

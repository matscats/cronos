use std::collections::BTreeMap;

use cronos_raft::protocol::{Message, NodeId};
use fastrand::Rng;

use crate::faults::Faults;
use crate::simulator::Command;

#[derive(Debug, Clone)]
pub struct Packet {
    pub from: NodeId,
    pub to: NodeId,
    pub message: Message<Command>,
}

#[derive(Default)]
pub struct Network {
    in_transit: BTreeMap<(u64, u64), Packet>,
    sent: u64,
}

impl Network {
    pub fn send(&mut self, packet: Packet, now: u64, faults: &Faults, rng: &mut Rng) {
        if rng.f64() < faults.loss {
            return;
        }

        self.enqueue(packet.clone(), now + rng.u64(1..=faults.max_delay));

        if rng.f64() < faults.duplication {
            self.enqueue(packet, now + rng.u64(1..=faults.max_delay));
        }
    }

    pub fn next_delivery(&mut self, now: u64) -> Option<Packet> {
        let entry = self.in_transit.first_entry()?;
        let (deliver_at, _) = *entry.key();

        (deliver_at <= now).then(|| entry.remove())
    }

    fn enqueue(&mut self, packet: Packet, deliver_at: u64) {
        self.in_transit.insert((deliver_at, self.sent), packet);
        self.sent += 1;
    }
}

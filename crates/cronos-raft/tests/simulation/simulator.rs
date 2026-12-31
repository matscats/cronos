use std::collections::BTreeMap;

use cronos_raft::node::Node;
use cronos_raft::protocol::{Input, NodeId, Output, PersistentState, Term};
use fastrand::Rng;

use crate::network::{Network, Packet};

pub struct Simulator {
    nodes: BTreeMap<NodeId, Node>,
    disks: BTreeMap<NodeId, PersistentState>,
    network: Network,
    now: u64,
    leaders: BTreeMap<Term, NodeId>,
    history: Vec<String>,
}

impl Simulator {
    pub fn new(cluster_size: u64, seed: u64) -> Self {
        let mut rng = Rng::with_seed(seed);
        let ids: Vec<NodeId> = (1..=cluster_size).map(NodeId::new).collect();
        let nodes = ids
            .iter()
            .map(|id| {
                let peers = ids.iter().copied().filter(|peer| peer != id).collect();
                let node = Node::new(*id, peers, PersistentState::default(), rng.u64(..));
                (*id, node)
            })
            .collect();

        Self {
            nodes,
            disks: BTreeMap::new(),
            network: Network::default(),
            now: 0,
            leaders: BTreeMap::new(),
            history: vec![],
        }
    }

    pub fn run(&mut self, ticks: u64) {
        (0..ticks).for_each(|_| self.tick());
    }

    pub fn leaders(&self) -> Vec<(NodeId, Term)> {
        self.nodes
            .iter()
            .filter(|(_, node)| node.is_leader())
            .map(|(id, node)| (*id, node.term()))
            .collect()
    }

    pub fn history(&self) -> &[String] {
        &self.history
    }

    fn tick(&mut self) {
        self.now += 1;

        while let Some(Packet { from, to, message }) = self.network.next_delivery(self.now) {
            self.log(format!(
                "{from} -> {to}: {:?}, {}",
                message.kind, message.term
            ));
            self.step(to, Input::Received { from, message });
        }

        let ids: Vec<NodeId> = self.nodes.keys().copied().collect();
        ids.into_iter().for_each(|id| self.step(id, Input::Tick));
    }

    fn step(&mut self, id: NodeId, input: Input) {
        let node = self.nodes.get_mut(&id).unwrap();

        for output in node.step(input) {
            match output {
                Output::Persist(state) => {
                    self.disks.insert(id, state);
                }
                Output::Send { to, message } => {
                    let from = id;
                    self.network.send(Packet { from, to, message }, self.now);
                }
            }
        }

        self.check_leader(id);
    }

    fn check_leader(&mut self, id: NodeId) {
        let node = &self.nodes[&id];
        if !node.is_leader() {
            return;
        }

        let term = node.term();
        match self.leaders.insert(term, id) {
            None => self.log(format!("{id} leads {term}")),
            Some(leader) => assert_eq!(leader, id, "two leaders in {term}"),
        }
    }

    fn log(&mut self, event: String) {
        self.history.push(format!("tick {:>3}  {event}", self.now));
    }
}

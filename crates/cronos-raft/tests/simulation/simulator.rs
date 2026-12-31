use std::collections::{BTreeMap, BTreeSet};

use cronos_raft::log::Payload;
use cronos_raft::node::{Node, NodeConfig};
use cronos_raft::protocol::{Input, NodeId, Output, Term};
use fastrand::Rng;

use crate::describe::describe;
use crate::disk::Disk;
use crate::faults::Faults;
use crate::invariants::Invariants;
use crate::log_invariants::LogInvariants;
use crate::network::{Network, Packet};

pub type Command = u64;

pub struct Simulator {
    ids: Vec<NodeId>,
    running: BTreeMap<NodeId, Node<Command>>,
    disks: BTreeMap<NodeId, Disk>,
    isolated: BTreeSet<NodeId>,
    network: Network,
    faults: Faults,
    invariants: Invariants,
    log_invariants: LogInvariants,
    last_command: Command,
    max_entries_per_message: usize,
    rng: Rng,
    now: u64,
    history: Vec<String>,
}

impl Simulator {
    pub fn new(cluster_size: u64, seed: u64, faults: Faults) -> Self {
        let mut simulator = Self {
            ids: (1..=cluster_size).map(NodeId::new).collect(),
            running: BTreeMap::new(),
            disks: BTreeMap::new(),
            isolated: BTreeSet::new(),
            network: Network::default(),
            faults,
            invariants: Invariants::new(seed),
            log_invariants: LogInvariants::new(seed),
            last_command: 0,
            max_entries_per_message: 1 + seed as usize % 3,
            rng: Rng::with_seed(seed),
            now: 0,
            history: vec![],
        };
        simulator.start_stopped_nodes();
        simulator
    }

    pub fn run(&mut self, ticks: u64) {
        (0..ticks).for_each(|_| self.tick());
    }

    pub fn propose(&mut self) {
        for (leader, _) in self.leaders() {
            self.last_command += 1;
            self.log(format!(
                "{leader} is asked for command {}",
                self.last_command
            ));
            self.step(leader, Input::Proposed(self.last_command));
        }
    }

    pub fn ids(&self) -> &[NodeId] {
        &self.ids
    }

    pub fn last_command(&self) -> Command {
        self.last_command
    }

    pub fn last_delivered(&self, id: NodeId) -> Option<&Payload<Command>> {
        self.log_invariants.last_delivered(id)
    }

    pub fn committed_commands(&self) -> usize {
        self.log_invariants.committed_commands()
    }

    pub fn leaders(&self) -> Vec<(NodeId, Term)> {
        self.running
            .iter()
            .filter(|(_, node)| node.is_leader())
            .map(|(id, node)| (*id, node.term()))
            .collect()
    }

    pub fn terms_with_leader(&self) -> usize {
        self.invariants.terms_with_leader()
    }

    pub fn history(&self) -> &[String] {
        &self.history
    }

    pub fn crash(&mut self, id: NodeId) {
        self.running.remove(&id);
        self.log(format!("{id} crashed"));
    }

    pub fn isolate(&mut self, id: NodeId) {
        self.isolated.insert(id);
        self.log(format!("{id} is isolated"));
    }

    pub fn heal(&mut self) {
        self.log("all faults stopped".to_string());
        self.faults = Faults::none();
        self.isolated.clear();
        self.start_stopped_nodes();
    }

    fn start_stopped_nodes(&mut self) {
        for id in self.ids.clone() {
            if !self.running.contains_key(&id) {
                self.start(id);
            }
        }
    }

    fn start(&mut self, id: NodeId) {
        let peers = self
            .ids
            .iter()
            .copied()
            .filter(|peer| *peer != id)
            .collect();
        let disk = self.disks.entry(id).or_default();
        let state = disk.state;
        let config = NodeConfig {
            id,
            peers,
            max_entries_per_message: self.max_entries_per_message,
            seed: self.rng.u64(..),
        };
        let node = Node::new(config, state, disk.log());

        self.log_invariants.forget_deliveries(id);
        self.running.insert(id, node);
        self.log(format!("{id} started in {}", state.term));
    }

    fn tick(&mut self) {
        self.now += 1;
        self.inject_faults();
        self.deliver_messages();

        for id in self.ids.clone() {
            self.step(id, Input::Tick);
        }
    }

    fn inject_faults(&mut self) {
        for id in self.ids.clone() {
            let is_running = self.running.contains_key(&id);
            let is_isolated = self.isolated.contains(&id);

            if is_running && self.happens(self.faults.crash) {
                self.crash(id);
            }
            if !is_running && self.happens(self.faults.restart) {
                self.start(id);
            }
            if !is_isolated && self.happens(self.faults.isolation) {
                self.isolate(id);
            }
            if is_isolated && self.happens(self.faults.reconnection) {
                self.isolated.remove(&id);
                self.log(format!("{id} is reconnected"));
            }
        }
    }

    fn deliver_messages(&mut self) {
        while let Some(Packet { from, to, message }) = self.network.next_delivery(self.now) {
            let is_reachable = self.running.contains_key(&to)
                && !self.isolated.contains(&from)
                && !self.isolated.contains(&to);

            if is_reachable {
                self.log(format!(
                    "{from} -> {to}: {} ({})",
                    describe(&message.kind),
                    message.term
                ));
                self.step(to, Input::Received { from, message });
            }
        }
    }

    fn step(&mut self, id: NodeId, input: Input<Command>) {
        let Some(node) = self.running.get_mut(&id) else {
            return;
        };
        let outputs = node.step(input);

        let crashes = !outputs.is_empty() && self.happens(self.faults.crash_during_step);
        let handled = if crashes {
            self.rng.usize(..outputs.len())
        } else {
            outputs.len()
        };
        outputs
            .into_iter()
            .take(handled)
            .for_each(|output| self.handle(id, output));

        if crashes {
            self.crash(id);
            return;
        }

        self.check_leader(id);
    }

    fn handle(&mut self, id: NodeId, output: Output<Command>) {
        match output {
            Output::Persist(mut state) => {
                if self.faults.forgets_votes {
                    state.voted_for = None;
                }
                self.disks.entry(id).or_default().state = state;
            }
            Output::PersistEntries { from, entries } => {
                let disk = self.disks.entry(id).or_default();
                disk.replace_entries(from, entries);
                self.log_invariants.check_stored(id, &disk.log(), from);
            }
            Output::Send { to, message } => {
                self.invariants.check_sent(id, to, &message);
                let packet = Packet {
                    from: id,
                    to,
                    message,
                };
                self.network
                    .send(packet, self.now, &self.faults, &mut self.rng);
            }
            Output::Committed { index, payload } => {
                let node = &self.running[&id];
                let entry = node.log().get(index).unwrap();
                assert_eq!(entry.payload, payload);
                self.log_invariants
                    .check_delivered(id, node.term(), index, entry);
                self.log(format!("{id} delivers {index}: {payload:?}"));
            }
            Output::Rejected(_) => {}
        }
    }

    fn check_leader(&mut self, id: NodeId) {
        let node = &self.running[&id];
        if !node.is_leader() {
            return;
        }

        let term = node.term();
        if self.invariants.check_leader(id, term) {
            self.log_invariants.check_new_leader(id, term, node.log());
            self.log(format!("{id} leads {term}"));
        }
    }

    fn happens(&mut self, probability: f64) -> bool {
        self.rng.f64() < probability
    }

    fn log(&mut self, event: String) {
        self.history.push(format!("tick {:>3}  {event}", self.now));
    }
}

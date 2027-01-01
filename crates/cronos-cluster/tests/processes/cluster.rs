use std::collections::BTreeMap;
use std::net::TcpListener;
use std::process::Command;

use tempfile::{TempDir, tempdir};

use crate::process::{Process, wait_until};
use crate::program::program;

pub struct Cluster {
    directory: TempDir,
    addresses: Vec<String>,
    running: BTreeMap<usize, Process>,
}

impl Cluster {
    pub fn start(size: usize) -> Self {
        let mut cluster = Self {
            directory: tempdir().unwrap(),
            addresses: (0..size).map(|_| free_address()).collect(),
            running: BTreeMap::new(),
        };
        (1..=size).for_each(|node| cluster.start_node(node));

        cluster
    }

    pub fn start_node(&mut self, node: usize) {
        let process = Process::start(
            Command::new(program())
                .arg(node.to_string())
                .arg(self.directory.path().join(node.to_string()))
                .args(&self.addresses),
        );
        self.running.insert(node, process);
    }

    pub fn kill(&mut self, node: usize) {
        self.running.remove(&node);
    }

    pub fn node(&mut self, node: usize) -> &mut Process {
        self.running.get_mut(&node).unwrap()
    }

    pub fn address(&self, node: usize) -> &str {
        &self.addresses[node - 1]
    }

    pub fn leader(&self) -> usize {
        self.leader_except(0)
    }

    pub fn leader_except(&self, excluded: usize) -> usize {
        let mut leader = None;
        wait_until("a leader", || {
            leader = self
                .running
                .iter()
                .find(|(node, process)| **node != excluded && process.is_leader())
                .map(|(node, _)| *node);
            leader.is_some()
        });

        leader.unwrap()
    }

    pub fn wait_for_commands(&self, expected: &[String]) {
        for (node, process) in &self.running {
            wait_until(&format!("the commands in node {node}"), || {
                process.committed().len() >= expected.len()
            });
        }

        let first = self.running.values().next().unwrap().committed();
        assert_eq!(commands(&first), expected);
        for process in self.running.values() {
            assert_eq!(process.committed(), first);
        }
    }
}

pub fn free_address() -> String {
    loop {
        let address = format!("127.0.0.1:{}", fastrand::u16(20_000..30_000));
        if TcpListener::bind(&address).is_ok() {
            return address;
        }
    }
}

fn commands(committed: &[String]) -> Vec<&str> {
    committed
        .iter()
        .map(|line| line.split_once(": ").unwrap().1)
        .collect()
}

use cronos_raft::node::{Node, NodeConfig};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::net::TcpListener;
use tokio::sync::mpsc;

use super::runtime::Runtime;
use super::{ClusterConfig, ClusterError, ClusterEvent};
use crate::storage::RaftStorage;
use crate::transport::Transport;

const PROPOSAL_QUEUE_SIZE: usize = 16;
const MAX_ENTRIES_PER_MESSAGE: usize = 64;
const MAX_COMMAND_BYTES: usize = 32 * 1024;

pub struct Cluster<C> {
    proposals: mpsc::Sender<C>,
    events: mpsc::UnboundedReceiver<Result<ClusterEvent<C>, ClusterError>>,
}

impl<C: Clone + Serialize + DeserializeOwned + Send + 'static> Cluster<C> {
    pub fn join(config: ClusterConfig, listener: TcpListener) -> Result<Self, ClusterError> {
        let (storage, recovered) = RaftStorage::open(&config.directory)?;
        let node_config = NodeConfig {
            id: config.id,
            peers: config.peers.keys().copied().collect(),
            max_entries_per_message: MAX_ENTRIES_PER_MESSAGE,
            seed: fastrand::u64(..),
        };
        let (proposals, proposed) = mpsc::channel(PROPOSAL_QUEUE_SIZE);
        let (notifier, events) = mpsc::unbounded_channel();

        let runtime = Runtime {
            node: Node::new(node_config, recovered.state(), recovered.into_log()),
            storage,
            transport: Transport::start(config.id, listener, &config.peers),
            proposals: proposed,
            events: notifier,
        };
        tokio::spawn(runtime.run());

        Ok(Self { proposals, events })
    }

    pub async fn propose(&self, command: C) -> Result<(), ClusterError> {
        let size = serde_json::to_vec(&command)
            .expect("a command always fits in JSON")
            .len();
        if size > MAX_COMMAND_BYTES {
            return Err(ClusterError::CommandTooLarge {
                size,
                limit: MAX_COMMAND_BYTES,
            });
        }

        self.proposals
            .send(command)
            .await
            .map_err(|_| ClusterError::Stopped)
    }

    pub async fn next_event(&mut self) -> Result<ClusterEvent<C>, ClusterError> {
        self.events.recv().await.ok_or(ClusterError::Stopped)?
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::net::SocketAddr;
    use std::path::Path;
    use std::time::Duration;

    use cronos_raft::protocol::NodeId;
    use tempfile::{TempDir, tempdir};
    use tokio::time::{sleep, timeout};

    use super::*;

    const PATIENCE: Duration = Duration::from_secs(30);
    const JSON_QUOTES: usize = 2;

    struct Member {
        cluster: Cluster<String>,
        committed: Vec<String>,
    }

    impl Member {
        fn join(
            id: u64,
            listener: TcpListener,
            addresses: &BTreeMap<NodeId, SocketAddr>,
            directory: &Path,
        ) -> Result<Self, ClusterError> {
            let id = NodeId::new(id);
            let mut peers = addresses.clone();
            peers.remove(&id);
            let config = ClusterConfig {
                id,
                peers,
                directory: directory.to_path_buf(),
            };

            Ok(Self {
                cluster: Cluster::join(config, listener)?,
                committed: vec![],
            })
        }

        async fn submit(&mut self, proposed: &str) -> bool {
            self.cluster.propose(proposed.to_string()).await.unwrap();

            loop {
                match self.cluster.next_event().await.unwrap() {
                    ClusterEvent::Rejected(_) => return false,
                    ClusterEvent::Committed { command, .. } => {
                        self.committed.push(command.clone());
                        if command == proposed {
                            return true;
                        }
                    }
                    ClusterEvent::BecameLeader | ClusterEvent::LostLeadership => {}
                }
            }
        }

        async fn wait_for(&mut self, count: usize) {
            while self.committed.len() < count {
                if let ClusterEvent::Committed { command, .. } =
                    self.cluster.next_event().await.unwrap()
                {
                    self.committed.push(command);
                }
            }
        }
    }

    async fn submit_to_leader(members: &mut [Member], command: &str) {
        loop {
            for member in members.iter_mut() {
                if member.submit(command).await {
                    return;
                }
            }
            sleep(Duration::from_millis(100)).await;
        }
    }

    async fn listen(count: u64) -> (Vec<TcpListener>, BTreeMap<NodeId, SocketAddr>) {
        let mut listeners = vec![];
        let mut addresses = BTreeMap::new();

        for id in 1..=count {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            addresses.insert(NodeId::new(id), listener.local_addr().unwrap());
            listeners.push(listener);
        }

        (listeners, addresses)
    }

    fn directories(count: usize) -> Vec<TempDir> {
        (0..count).map(|_| tempdir().unwrap()).collect()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn every_node_delivers_the_same_commands_in_order() {
        let (listeners, addresses) = listen(3).await;
        let directories = directories(3);
        let mut members: Vec<Member> = (1..)
            .zip(listeners)
            .zip(&directories)
            .map(|((id, listener), directory)| {
                Member::join(id, listener, &addresses, directory.path()).unwrap()
            })
            .collect();
        let commands: Vec<String> = (1..=20).map(|number| format!("command {number}")).collect();

        timeout(PATIENCE, async {
            for command in &commands {
                submit_to_leader(&mut members, command).await;
            }
            for member in &mut members {
                member.wait_for(commands.len()).await;
                assert_eq!(member.committed, commands);
            }
        })
        .await
        .expect("the cluster took too long");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_late_node_receives_more_than_one_full_message() {
        let (mut listeners, addresses) = listen(3).await;
        let directories = directories(3);
        let late_listener = listeners.pop().unwrap();
        let mut members: Vec<Member> = (1..)
            .zip(listeners)
            .zip(&directories)
            .map(|((id, listener), directory)| {
                Member::join(id, listener, &addresses, directory.path()).unwrap()
            })
            .collect();
        let largest = MAX_COMMAND_BYTES - JSON_QUOTES;
        let commands: Vec<String> = (0..MAX_ENTRIES_PER_MESSAGE + 10)
            .map(|number| format!("{number:0largest$}"))
            .collect();

        timeout(PATIENCE, async {
            for command in &commands {
                submit_to_leader(&mut members, command).await;
            }

            let mut late =
                Member::join(3, late_listener, &addresses, directories[2].path()).unwrap();
            late.wait_for(commands.len()).await;
            assert!(
                late.committed == commands,
                "the late node has other commands"
            );
        })
        .await
        .expect("the cluster took too long");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn delivers_the_committed_commands_again_after_a_restart() {
        let directory = tempdir().unwrap();

        timeout(PATIENCE, async {
            let (mut listeners, addresses) = listen(1).await;
            let listener = listeners.pop().unwrap();
            let mut member = Member::join(1, listener, &addresses, directory.path()).unwrap();
            submit_to_leader(std::slice::from_mut(&mut member), "backup").await;
            drop(member);

            let mut restarted = loop {
                let (mut listeners, addresses) = listen(1).await;
                let listener = listeners.pop().unwrap();
                match Member::join(1, listener, &addresses, directory.path()) {
                    Ok(member) => break member,
                    Err(_) => sleep(Duration::from_millis(20)).await,
                }
            };
            restarted.wait_for(1).await;
            assert_eq!(restarted.committed, ["backup"]);
        })
        .await
        .expect("the node took too long");
    }

    #[tokio::test]
    async fn refuses_a_command_that_does_not_fit_in_a_message() {
        let directory = tempdir().unwrap();
        let (mut listeners, addresses) = listen(1).await;
        let listener = listeners.pop().unwrap();
        let member = Member::join(1, listener, &addresses, directory.path()).unwrap();

        let error = member
            .cluster
            .propose("x".repeat(MAX_COMMAND_BYTES))
            .await
            .unwrap_err();

        assert!(matches!(error, ClusterError::CommandTooLarge { .. }));
    }
}

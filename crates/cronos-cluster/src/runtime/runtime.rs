use std::time::Duration;

use cronos_raft::log::Payload;
use cronos_raft::node::Node;
use cronos_raft::protocol::{Input, Output};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::sync::mpsc;
use tokio::time::{MissedTickBehavior, interval};

use super::{ClusterError, ClusterEvent};
use crate::storage::{RaftStorage, StorageError};
use crate::transport::Transport;

const TICK: Duration = Duration::from_millis(100);

pub(super) struct Runtime<C> {
    pub(super) node: Node<C>,
    pub(super) storage: RaftStorage<C>,
    pub(super) transport: Transport<C>,
    pub(super) proposals: mpsc::Receiver<C>,
    pub(super) events: mpsc::UnboundedSender<Result<ClusterEvent<C>, ClusterError>>,
}

impl<C: Clone + Serialize + DeserializeOwned + Send + 'static> Runtime<C> {
    pub(super) async fn run(mut self) {
        if let Err(error) = self.drive_node().await {
            let _ = self.events.send(Err(error.into()));
        }
    }

    async fn drive_node(&mut self) -> Result<(), StorageError> {
        let mut clock = interval(TICK);
        clock.set_missed_tick_behavior(MissedTickBehavior::Delay);

        loop {
            let input = tokio::select! {
                _ = clock.tick() => Input::Tick,
                Some((from, message)) = self.transport.receive() => Input::Received { from, message },
                proposal = self.proposals.recv() => match proposal {
                    Some(command) => Input::Proposed(command),
                    None => return Ok(()),
                },
            };

            self.step(input)?;
        }
    }

    fn step(&mut self, input: Input<C>) -> Result<(), StorageError> {
        let was_leader = self.node.is_leader();

        for output in self.node.step(input) {
            self.handle(output)?;
        }

        match (was_leader, self.node.is_leader()) {
            (false, true) => self.notify(ClusterEvent::BecameLeader),
            (true, false) => self.notify(ClusterEvent::LostLeadership),
            _ => {}
        }

        Ok(())
    }

    fn handle(&mut self, output: Output<C>) -> Result<(), StorageError> {
        match output {
            Output::Persist(state) => self.storage.save_state(state)?,
            Output::PersistEntries { from, entries } => self.storage.save_entries(from, entries)?,
            Output::Send { to, message } => self.transport.send(to, message),
            Output::Committed {
                index,
                payload: Payload::Command(command),
            } => self.notify(ClusterEvent::Committed { index, command }),
            Output::Committed {
                payload: Payload::Noop,
                ..
            } => {}
            Output::Rejected(command) => self.notify(ClusterEvent::Rejected(command)),
        }

        Ok(())
    }

    fn notify(&self, event: ClusterEvent<C>) {
        let _ = self.events.send(Ok(event));
    }
}

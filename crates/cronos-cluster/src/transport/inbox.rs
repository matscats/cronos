use std::collections::BTreeSet;

use cronos_raft::protocol::NodeId;
use serde::de::DeserializeOwned;
use tokio::sync::mpsc;
use tonic::{Request, Response, Status};

use super::envelope::Envelope;
use super::proto;

pub(super) struct Inbox<C> {
    id: NodeId,
    peers: BTreeSet<NodeId>,
    received: mpsc::Sender<Envelope<C>>,
}

impl<C> Inbox<C> {
    pub(super) fn new(
        id: NodeId,
        peers: BTreeSet<NodeId>,
        received: mpsc::Sender<Envelope<C>>,
    ) -> Self {
        Self {
            id,
            peers,
            received,
        }
    }
}

#[tonic::async_trait]
impl<C: DeserializeOwned + Send + 'static> proto::raft_server::Raft for Inbox<C> {
    async fn deliver(
        &self,
        request: Request<proto::Envelope>,
    ) -> Result<Response<proto::Delivered>, Status> {
        let envelope = Envelope::try_from(request.into_inner())
            .map_err(|error| Status::invalid_argument(error.to_string()))?;

        if envelope.to != self.id {
            return Err(Status::failed_precondition(format!("this is {}", self.id)));
        }
        if !self.peers.contains(&envelope.from) {
            return Err(Status::permission_denied(format!(
                "{} is not in this cluster",
                envelope.from
            )));
        }

        self.received
            .send(envelope)
            .await
            .map_err(|_| Status::unavailable("this node is stopping"))?;

        Ok(Response::new(proto::Delivered {}))
    }
}

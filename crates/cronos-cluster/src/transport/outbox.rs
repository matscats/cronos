use std::net::SocketAddr;
use std::time::Duration;

use serde::Serialize;
use tokio::sync::mpsc;
use tonic::transport::{Channel, Endpoint};

use super::envelope::Envelope;
use super::proto;
use super::proto::raft_client::RaftClient;

const CONNECT_TIMEOUT: Duration = Duration::from_millis(500);
const DELIVERY_TIMEOUT: Duration = Duration::from_secs(1);

pub(super) struct Outbox<C> {
    client: RaftClient<Channel>,
    queue: mpsc::Receiver<Envelope<C>>,
}

impl<C: Serialize> Outbox<C> {
    pub(super) fn new(address: SocketAddr, queue: mpsc::Receiver<Envelope<C>>) -> Self {
        let channel = Endpoint::from_shared(format!("http://{address}"))
            .expect("a socket address is always a valid host")
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(DELIVERY_TIMEOUT)
            .connect_lazy();

        Self {
            client: RaftClient::new(channel),
            queue,
        }
    }

    pub(super) async fn run(mut self) {
        while let Some(envelope) = self.queue.recv().await {
            let envelope = proto::Envelope::from(envelope);
            let _ = self.client.deliver(envelope).await;
        }
    }
}

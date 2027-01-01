use std::collections::BTreeMap;
use std::net::SocketAddr;

use cronos_raft::protocol::{Message, NodeId};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tonic::transport::Server;
use tonic::transport::server::TcpIncoming;

use super::envelope::Envelope;
use super::inbox::Inbox;
use super::outbox::Outbox;
use super::proto::raft_server::RaftServer;

const QUEUE_SIZE: usize = 16;

pub struct Transport<C> {
    id: NodeId,
    queues: BTreeMap<NodeId, mpsc::Sender<Envelope<C>>>,
    received: mpsc::Receiver<Envelope<C>>,
    _tasks: JoinSet<()>,
}

impl<C: Serialize + DeserializeOwned + Send + 'static> Transport<C> {
    pub fn start(id: NodeId, listener: TcpListener, peers: &BTreeMap<NodeId, SocketAddr>) -> Self {
        let mut tasks = JoinSet::new();
        let (sender, received) = mpsc::channel(QUEUE_SIZE);

        let inbox = Inbox::new(id, peers.keys().copied().collect(), sender);
        let server = Server::builder()
            .add_service(RaftServer::new(inbox))
            .serve_with_incoming(TcpIncoming::from(listener));
        tasks.spawn(async {
            let _ = server.await;
        });

        let queues = peers
            .iter()
            .map(|(peer, address)| {
                let (sender, queue) = mpsc::channel(QUEUE_SIZE);
                tasks.spawn(Outbox::new(*address, queue).run());
                (*peer, sender)
            })
            .collect();

        Self {
            id,
            queues,
            received,
            _tasks: tasks,
        }
    }

    pub fn send(&self, to: NodeId, message: Message<C>) {
        let envelope = Envelope {
            from: self.id,
            to,
            message,
        };

        if let Some(queue) = self.queues.get(&to) {
            let _ = queue.try_send(envelope);
        }
    }

    pub async fn receive(&mut self) -> Option<(NodeId, Message<C>)> {
        let Envelope { from, message, .. } = self.received.recv().await?;

        Some((from, message))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use cronos_raft::protocol::{MessageKind, Term};
    use tokio::io::AsyncWriteExt;
    use tokio::net::TcpStream;
    use tokio::time::{sleep, timeout};
    use tonic::Code;

    use super::super::proto;
    use super::super::proto::raft_client::RaftClient;
    use super::*;

    type Command = String;

    fn id(id: u64) -> NodeId {
        NodeId::new(id)
    }

    fn vote(term: u64) -> Message<Command> {
        Message {
            term: Term::new(term),
            kind: MessageKind::VoteReply { granted: true },
        }
    }

    async fn listen() -> (TcpListener, SocketAddr) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        (listener, address)
    }

    async fn receive(transport: &mut Transport<Command>) -> (NodeId, Message<Command>) {
        timeout(Duration::from_secs(5), transport.receive())
            .await
            .expect("no message arrived")
            .unwrap()
    }

    #[tokio::test]
    async fn delivers_messages_in_both_directions() {
        let (first_listener, first_address) = listen().await;
        let (second_listener, second_address) = listen().await;
        let mut first = Transport::start(
            id(1),
            first_listener,
            &BTreeMap::from([(id(2), second_address)]),
        );
        let mut second = Transport::start(
            id(2),
            second_listener,
            &BTreeMap::from([(id(1), first_address)]),
        );

        first.send(id(2), vote(1));
        first.send(id(2), vote(2));
        assert_eq!(receive(&mut second).await, (id(1), vote(1)));
        assert_eq!(receive(&mut second).await, (id(1), vote(2)));

        second.send(id(1), vote(3));
        assert_eq!(receive(&mut first).await, (id(2), vote(3)));
    }

    #[tokio::test]
    async fn drops_messages_until_the_peer_starts() {
        let (first_listener, first_address) = listen().await;
        let (second_listener, second_address) = listen().await;
        drop(second_listener);

        let first = Transport::start(
            id(1),
            first_listener,
            &BTreeMap::from([(id(2), second_address)]),
        );
        for _ in 0..10 * QUEUE_SIZE {
            first.send(id(2), vote(1));
        }
        sleep(Duration::from_millis(300)).await;

        let listener = TcpListener::bind(second_address).await.unwrap();
        let mut second: Transport<Command> =
            Transport::start(id(2), listener, &BTreeMap::from([(id(1), first_address)]));
        first.send(id(2), vote(2));

        assert_eq!(receive(&mut second).await, (id(1), vote(2)));
    }

    #[tokio::test]
    async fn refuses_strangers_and_garbage_and_keeps_working() {
        let (listener, address) = listen().await;
        let mut transport: Transport<Command> =
            Transport::start(id(1), listener, &BTreeMap::from([(id(2), address)]));
        let mut client = RaftClient::connect(format!("http://{address}"))
            .await
            .unwrap();
        let envelope = |from, to| {
            proto::Envelope::from(Envelope {
                from: id(from),
                to: id(to),
                message: vote(1),
            })
        };

        TcpStream::connect(address)
            .await
            .unwrap()
            .write_all(b"garbage\n")
            .await
            .unwrap();
        for (refused, code) in [
            (envelope(9, 1), Code::PermissionDenied),
            (envelope(2, 3), Code::FailedPrecondition),
            (proto::Envelope::default(), Code::InvalidArgument),
        ] {
            assert_eq!(client.deliver(refused).await.unwrap_err().code(), code);
        }

        client.deliver(envelope(2, 1)).await.unwrap();
        assert_eq!(receive(&mut transport).await, (id(2), vote(1)));
    }
}

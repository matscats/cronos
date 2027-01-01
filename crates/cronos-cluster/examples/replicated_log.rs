use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::io::stdin;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::thread;

use cronos_cluster::runtime::{Cluster, ClusterConfig, ClusterEvent};
use cronos_raft::protocol::NodeId;
use tokio::net::TcpListener;
use tokio::sync::mpsc;

const USAGE: &str = "usage: replicated_log <node> [<directory> <address of node 1> ...]";
const DEFAULT_ADDRESSES: [&str; 3] = ["127.0.0.1:7101", "127.0.0.1:7102", "127.0.0.1:7103"];

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let (address, config) = parse_arguments(env::args().skip(1).collect())?;
    let listener = TcpListener::bind(address).await?;
    let mut cluster = Cluster::join(config, listener)?;
    let mut lines = read_lines();

    println!("listening on {address}");

    loop {
        tokio::select! {
            event = cluster.next_event() => show(event?),
            line = lines.recv() => match line {
                Some(line) => propose(&cluster, line).await,
                None => return Ok(()),
            },
        }
    }
}

fn parse_arguments(arguments: Vec<String>) -> Result<(SocketAddr, ClusterConfig), Box<dyn Error>> {
    let (node, rest) = arguments.split_first().ok_or(USAGE)?;
    let (directory, addresses) = match rest.split_first() {
        Some((directory, addresses)) => (PathBuf::from(directory), addresses.to_vec()),
        None => (
            PathBuf::from(format!("target/replicated_log/node-{node}")),
            DEFAULT_ADDRESSES.map(String::from).to_vec(),
        ),
    };

    let id = NodeId::new(node.parse()?);
    let mut peers = (1..)
        .map(NodeId::new)
        .zip(addresses)
        .map(|(id, address)| Ok((id, address.parse()?)))
        .collect::<Result<BTreeMap<NodeId, SocketAddr>, Box<dyn Error>>>()?;
    let address = peers.remove(&id).ok_or(USAGE)?;

    Ok((
        address,
        ClusterConfig {
            id,
            peers,
            directory,
        },
    ))
}

fn read_lines() -> mpsc::Receiver<String> {
    let (sender, lines) = mpsc::channel(1);

    thread::spawn(move || {
        stdin()
            .lines()
            .map_while(Result::ok)
            .try_for_each(|line| sender.blocking_send(line))
    });

    lines
}

async fn propose(cluster: &Cluster<String>, line: String) {
    if let Err(error) = cluster.propose(line).await {
        eprintln!("{error}");
    }
}

fn show(event: ClusterEvent<String>) {
    match event {
        ClusterEvent::Committed { index, command } => println!("committed {index}: {command}"),
        ClusterEvent::Rejected(command) => println!("rejected, not the leader: {command}"),
        ClusterEvent::BecameLeader => println!("this node is now the leader"),
        ClusterEvent::LostLeadership => println!("this node is no longer the leader"),
    }
}

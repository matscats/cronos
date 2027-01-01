use std::io::Write;
use std::net::TcpStream;
use std::process::Command;

use tempfile::tempdir;

use crate::cluster::{Cluster, free_address};
use crate::process::{Process, wait_until};
use crate::program::program;

const MORE_THAN_ONE_MESSAGE: usize = 150;

fn numbered(name: &str, count: usize) -> Vec<String> {
    (1..=count)
        .map(|number| format!("{name} {number}"))
        .collect()
}

fn submit(process: &mut Process, commands: &[String]) {
    commands.iter().for_each(|command| process.write(command));
}

#[test]
fn another_node_takes_over_when_the_leader_is_killed() {
    let mut cluster = Cluster::start(3);
    let mut commands = numbered("before", 3);
    let leader = cluster.leader();
    submit(cluster.node(leader), &commands);
    cluster.wait_for_commands(&commands);

    cluster.kill(leader);
    let successor = cluster.leader();
    let after = numbered("after", 3);
    submit(cluster.node(successor), &after);
    commands.extend(after);
    cluster.wait_for_commands(&commands);

    cluster.start_node(leader);
    cluster.wait_for_commands(&commands);
}

#[test]
fn a_node_that_was_away_catches_up() {
    let mut cluster = Cluster::start(3);
    let leader = cluster.leader();
    let away = leader % 3 + 1;
    cluster.kill(away);

    let commands = numbered("command", MORE_THAN_ONE_MESSAGE);
    submit(cluster.node(leader), &commands);
    cluster.wait_for_commands(&commands);

    cluster.start_node(away);
    cluster.wait_for_commands(&commands);
}

#[test]
fn committed_commands_survive_when_every_node_is_killed() {
    let mut cluster = Cluster::start(3);
    let commands = numbered("command", 5);
    let leader = cluster.leader();
    submit(cluster.node(leader), &commands);
    cluster.wait_for_commands(&commands);

    (1..=3).for_each(|node| cluster.kill(node));
    (1..=3).for_each(|node| cluster.start_node(node));

    cluster.wait_for_commands(&commands);
}

#[test]
fn a_paused_leader_steps_down_when_it_wakes_up() {
    let mut cluster = Cluster::start(3);
    let paused = cluster.leader();
    cluster.node(paused).signal("-STOP");

    let successor = cluster.leader_except(paused);
    let commands = numbered("command", 3);
    submit(cluster.node(successor), &commands);
    cluster.node(paused).write("too late");
    cluster.node(paused).signal("-CONT");

    wait_until("the old leader to step down", || {
        !cluster.node(paused).is_leader()
    });
    cluster.wait_for_commands(&commands);
}

#[test]
fn garbage_in_the_port_does_not_stop_a_node() {
    let mut cluster = Cluster::start(3);
    let leader = cluster.leader();
    for node in 1..=3 {
        let mut stream = TcpStream::connect(cluster.address(node)).unwrap();
        stream.write_all(&[0xff; 4096]).unwrap();
    }

    let commands = numbered("command", 3);
    submit(cluster.node(leader), &commands);

    cluster.wait_for_commands(&commands);
}

#[test]
fn a_node_stops_when_the_disk_fails() {
    let directory = tempdir().unwrap();
    let mut node = Process::start(
        Command::new("sh")
            .args(["-c", "trap '' XFSZ; ulimit -f 8; exec \"$@\"", "sh"])
            .arg(program())
            .arg("1")
            .arg(directory.path())
            .arg(free_address()),
    );
    wait_until("a leader", || node.is_leader());

    node.write("fits");
    wait_until("the first command", || node.committed().len() == 1);
    node.write(&"x".repeat(20_000));

    wait_until("the node to stop", || node.has_exited());
    assert!(!node.succeeded());
    assert_eq!(node.committed().len(), 1);
}

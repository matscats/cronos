use cronos_raft::log::Payload;

use crate::faults::Faults;
use crate::simulator::Simulator;

const ELECTION_TICKS: u64 = 200;
const REPLICATION_TICKS: u64 = 20;

fn with_leader(seed: u64) -> Simulator {
    let mut simulator = Simulator::new(3, seed, Faults::none());
    simulator.run(ELECTION_TICKS);
    simulator
}

fn run_with_commands(simulator: &mut Simulator) {
    for _ in 0..100 {
        simulator.run(10);
        simulator.propose();
    }
}

fn assert_delivered_by_all(simulator: &Simulator, seed: u64) {
    let command = Payload::Command(simulator.last_command());

    for id in simulator.ids() {
        assert_eq!(
            simulator.last_delivered(*id),
            Some(&command),
            "seed {seed}: {id}"
        );
    }
}

#[test]
fn tells_the_story_of_a_command() {
    let mut simulator = Simulator::new(3, 1, Faults::none());
    simulator.run(20);
    simulator.propose();
    simulator.run(5);

    println!("{}", simulator.history().join("\n"));
    assert_delivered_by_all(&simulator, 1);
}

#[test]
fn every_node_delivers_every_command_without_faults() {
    for seed in 0..100 {
        let mut simulator = with_leader(seed);
        run_with_commands(&mut simulator);
        simulator.run(REPLICATION_TICKS);

        assert_eq!(simulator.committed_commands(), 100, "seed {seed}");
        assert_delivered_by_all(&simulator, seed);
    }
}

#[test]
fn logs_stay_consistent_and_recover_from_severe_faults() {
    for cluster_size in [3, 5] {
        let mut committed = 0;

        for seed in 0..500 {
            let mut simulator = Simulator::new(cluster_size, seed, Faults::severe());
            run_with_commands(&mut simulator);
            committed += simulator.committed_commands();

            simulator.heal();
            simulator.run(ELECTION_TICKS);
            simulator.propose();
            simulator.run(REPLICATION_TICKS);
            assert_delivered_by_all(&simulator, seed);
        }

        println!("{cluster_size} nodes: {committed} commands committed under faults");
        assert!(committed > 3000, "too few commands: {committed}");
    }
}

#[test]
fn a_leader_without_a_majority_commits_nothing() {
    for seed in 0..200 {
        let mut simulator = with_leader(seed);
        let (leader, _) = simulator.leaders()[0];
        for id in simulator.ids().to_vec() {
            if id != leader {
                simulator.crash(id);
            }
        }
        run_with_commands(&mut simulator);

        assert_eq!(simulator.committed_commands(), 0, "seed {seed}");
    }
}

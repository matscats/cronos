use cronos_raft::protocol::{NodeId, Term};

use crate::faults::Faults;
use crate::simulator::Simulator;

const ELECTION_TICKS: u64 = 200;

fn with_leader(seed: u64) -> (Simulator, NodeId, Term) {
    let mut simulator = Simulator::new(3, seed, Faults::none());
    simulator.run(ELECTION_TICKS);
    let (leader, term) = simulator.leaders()[0];
    (simulator, leader, term)
}

fn run_with_severe_faults(cluster_size: u64, seed: u64) -> Simulator {
    let mut simulator = Simulator::new(cluster_size, seed, Faults::severe());
    simulator.run(1000);
    simulator
}

#[test]
fn stays_safe_and_recovers_from_severe_faults() {
    for cluster_size in [3, 5] {
        let mut terms_with_leader = 0;

        for seed in 0..500 {
            let mut simulator = run_with_severe_faults(cluster_size, seed);
            terms_with_leader += simulator.terms_with_leader();

            simulator.heal();
            simulator.run(ELECTION_TICKS);
            let leaders = simulator.leaders();
            assert_eq!(leaders.len(), 1, "seed {seed}: {leaders:?}");
        }

        println!("{cluster_size} nodes: {terms_with_leader} terms with a leader");
        assert!(
            terms_with_leader > 4000,
            "too few elections: {terms_with_leader}"
        );
    }
}

#[test]
fn replaces_a_crashed_leader() {
    for seed in 0..200 {
        let (mut simulator, old_leader, old_term) = with_leader(seed);
        simulator.crash(old_leader);
        simulator.run(ELECTION_TICKS);

        let (leader, term) = simulator.leaders()[0];
        assert_ne!(leader, old_leader, "seed {seed}");
        assert!(term > old_term, "seed {seed}");
    }
}

#[test]
fn an_isolated_leader_is_replaced_and_steps_down_when_it_returns() {
    for seed in 0..200 {
        let (mut simulator, old_leader, old_term) = with_leader(seed);
        simulator.isolate(old_leader);
        simulator.run(ELECTION_TICKS);
        assert_eq!(simulator.leaders().len(), 2, "seed {seed}");
        assert!(simulator.leaders().contains(&(old_leader, old_term)));

        simulator.heal();
        simulator.run(ELECTION_TICKS);
        let leaders = simulator.leaders();
        assert_eq!(leaders.len(), 1, "seed {seed}");
        assert!(leaders[0].1 > old_term, "seed {seed}");
    }
}

#[test]
fn a_minority_cannot_elect_a_leader() {
    for seed in 0..200 {
        let (mut simulator, leader, _) = with_leader(seed);
        let follower = (1..=3).map(NodeId::new).find(|id| *id != leader).unwrap();
        simulator.crash(leader);
        simulator.crash(follower);
        simulator.run(1000);

        assert_eq!(simulator.leaders(), [], "seed {seed}");
    }
}

#[test]
#[should_panic(expected = "voted twice")]
fn detects_a_disk_that_forgets_votes() {
    for seed in 0..500 {
        let faults = Faults {
            forgets_votes: true,
            ..Faults::severe()
        };
        Simulator::new(3, seed, faults).run(1000);
    }
}

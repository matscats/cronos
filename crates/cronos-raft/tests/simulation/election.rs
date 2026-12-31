use crate::faults::Faults;
use crate::simulator::Simulator;

const ELECTION_TICKS: u64 = 200;

fn run(seed: u64, ticks: u64) -> Simulator {
    let mut simulator = Simulator::new(3, seed, Faults::none());
    simulator.run(ticks);
    simulator
}

#[test]
fn tells_the_story_of_an_election() {
    let simulator = run(1, 25);

    println!("{}", simulator.history().join("\n"));
    assert_eq!(simulator.leaders().len(), 1);
}

#[test]
fn elects_one_leader_with_any_seed() {
    for seed in 0..1000 {
        let leaders = run(seed, ELECTION_TICKS).leaders();
        assert_eq!(leaders.len(), 1, "seed {seed}: {leaders:?}");
    }
}

#[test]
fn keeps_the_same_leader_without_faults() {
    for seed in 0..100 {
        let mut simulator = run(seed, ELECTION_TICKS);
        let leaders = simulator.leaders();
        simulator.run(1000);
        assert_eq!(simulator.leaders(), leaders, "seed {seed}");
    }
}

#[test]
fn the_same_seed_repeats_the_same_history() {
    assert_eq!(run(7, 200).history(), run(7, 200).history());
    assert_ne!(run(7, 200).history(), run(8, 200).history());
}

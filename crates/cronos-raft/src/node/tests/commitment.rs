use super::support::*;
use crate::log::{LogPosition, Payload};
use crate::protocol::Input;

#[test]
fn a_leader_commits_what_a_majority_stored() {
    let mut leader = leader_in_cluster_of_three();
    leader.step(Input::Proposed("backup"));

    assert_eq!(
        receive(&mut leader, 2, 1, accepted(2)),
        [
            committed(1, Payload::Noop),
            committed(2, Payload::Command("backup")),
        ]
    );
    assert_eq!(receive(&mut leader, 3, 1, accepted(2)), []);
    assert_eq!(receive(&mut leader, 2, 1, accepted(1)), []);
}

#[test]
fn a_minority_is_not_enough_to_commit() {
    let mut leader = candidate_in_cluster_of(5);
    receive(&mut leader, 2, 1, GRANTED);
    receive(&mut leader, 3, 1, GRANTED);

    assert_eq!(receive(&mut leader, 2, 1, accepted(1)), []);
    assert_eq!(receive(&mut leader, 2, 1, accepted(1)), []);
    assert_eq!(
        receive(&mut leader, 3, 1, accepted(1)),
        [committed(1, Payload::Noop)]
    );
}

#[test]
fn a_single_node_commits_after_storing() {
    let mut leader = candidate_in_cluster_of(1);

    assert_eq!(
        leader.step(Input::Proposed("backup")),
        [
            persist_entries(2, vec![entry(1, "backup")]),
            committed(2, Payload::Command("backup")),
        ]
    );
}

#[test]
fn entries_from_older_terms_wait_for_one_from_the_current_term() {
    let mut leader = restarted_node(state(1, None), &[1]);
    wait_for_election(&mut leader);
    receive(&mut leader, 2, 2, GRANTED);

    assert_eq!(commits(&receive(&mut leader, 2, 2, accepted(1))), []);
    assert_eq!(
        receive(&mut leader, 2, 2, accepted(2)),
        [
            committed(1, Payload::Command("command")),
            committed(2, Payload::Noop),
        ]
    );
}

#[test]
fn a_follower_commits_only_what_it_shares_with_the_leader() {
    let mut follower = restarted_node(state(1, None), &[1, 1, 1]);
    let command = Payload::Command("command");

    assert_eq!(
        receive(&mut follower, 2, 1, append(position(1, 1), vec![], 3)),
        [send(2, 1, accepted(1)), committed(1, command.clone())]
    );
    assert_eq!(
        receive(
            &mut follower,
            2,
            1,
            append(position(1, 1), entries(&[1, 1]), 2)
        ),
        [send(2, 1, accepted(3)), committed(2, command)]
    );
    assert_eq!(
        receive(
            &mut follower,
            2,
            1,
            append(LogPosition::default(), vec![], 1)
        ),
        [send(2, 1, accepted(0))]
    );
}

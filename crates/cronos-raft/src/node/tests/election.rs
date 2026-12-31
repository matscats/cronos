use super::support::*;
use crate::log::LogPosition;
use crate::node::election_timer::TIMEOUT_TICKS;
use crate::node::heartbeat_timer::HEARTBEAT_TICKS;
use crate::protocol::{Input, Output};

#[test]
fn asks_for_votes_after_a_timeout() {
    let mut node = node_in_cluster_of(3);

    assert_eq!(
        wait_for_election(&mut node),
        [
            Output::Persist(state(1, Some(1))),
            send(2, 1, request_vote(LogPosition::default())),
            send(3, 1, request_vote(LogPosition::default())),
        ]
    );
    assert!(!node.is_leader());
}

#[test]
fn a_majority_of_votes_elects_the_leader() {
    let mut node = candidate_in_cluster_of(3);
    receive(&mut node, 2, 1, GRANTED);

    assert!(node.is_leader());
    assert_eq!(node.term(), term(1));
}

#[test]
fn repeated_denied_and_old_votes_do_not_count() {
    let mut node = candidate_in_cluster_of(5);
    wait_for_election(&mut node);

    receive(&mut node, 2, 2, GRANTED);
    receive(&mut node, 2, 2, GRANTED);
    receive(&mut node, 3, 2, DENIED);
    receive(&mut node, 4, 1, GRANTED);
    assert!(!node.is_leader());

    receive(&mut node, 5, 2, GRANTED);
    assert!(node.is_leader());
}

#[test]
fn starts_a_new_term_when_nobody_wins() {
    let mut node = candidate_in_cluster_of(3);
    let outputs = wait_for_election(&mut node);

    assert_eq!(outputs[0], Output::Persist(state(2, Some(1))));
}

#[test]
fn a_single_node_elects_itself() {
    assert!(candidate_in_cluster_of(1).is_leader());
}

#[test]
fn votes_once_per_term() {
    let mut node = node_in_cluster_of(3);

    assert_eq!(
        receive(&mut node, 2, 1, request_vote(LogPosition::default())),
        [Output::Persist(state(1, Some(2))), send(2, 1, GRANTED)]
    );
    assert_eq!(
        receive(&mut node, 3, 1, request_vote(LogPosition::default())),
        [send(3, 1, DENIED)]
    );
    assert_eq!(
        receive(&mut node, 2, 1, request_vote(LogPosition::default())),
        [send(2, 1, GRANTED)]
    );
    assert_eq!(
        receive(&mut node, 3, 2, request_vote(LogPosition::default())),
        [Output::Persist(state(2, Some(3))), send(3, 2, GRANTED)]
    );
}

#[test]
fn remembers_its_vote_after_a_restart() {
    let mut node = restarted_node(state(1, Some(2)), &[]);

    assert_eq!(
        receive(&mut node, 3, 1, request_vote(LogPosition::default())),
        [send(3, 1, DENIED)]
    );
}

#[test]
fn answers_an_old_request_with_the_current_term() {
    let mut node = restarted_node(state(5, None), &[]);

    assert_eq!(
        receive(&mut node, 2, 4, request_vote(LogPosition::default())),
        [send(2, 5, DENIED)]
    );
}

#[test]
fn a_leader_steps_down_when_it_sees_a_higher_term() {
    let mut node = candidate_in_cluster_of(3);
    receive(&mut node, 2, 1, GRANTED);

    assert_eq!(
        receive(&mut node, 3, 2, DENIED),
        [Output::Persist(state(2, None))]
    );
    assert!(!node.is_leader());
}

#[test]
fn a_new_leader_announces_itself_and_repeats() {
    let mut node = candidate_in_cluster_of(3);
    let heartbeats =
        [2, 3].map(|peer| send(peer, 1, append(LogPosition::default(), vec![noop(1)], 0)));

    let outputs = receive(&mut node, 2, 1, GRANTED);
    assert_eq!(outputs[0], persist_entries(1, vec![noop(1)]));
    assert_eq!(outputs[1..], heartbeats);

    for _ in 0..3 {
        for _ in 1..HEARTBEAT_TICKS {
            assert_eq!(node.step(Input::Tick), []);
        }
        assert_eq!(node.step(Input::Tick), heartbeats);
    }
}

#[test]
fn votes_only_for_logs_at_least_as_up_to_date_as_its_own() {
    for (last_entry, vote) in [
        (position(2, 3), GRANTED),
        (position(2, 4), GRANTED),
        (position(3, 1), GRANTED),
        (position(2, 2), DENIED),
        (position(1, 9), DENIED),
    ] {
        let mut node = restarted_node(state(5, None), &[1, 2, 2]);
        let outputs = receive(&mut node, 2, 5, request_vote(last_entry));

        assert_eq!(outputs.last(), Some(&send(2, 5, vote)), "{last_entry:?}");
    }
}

#[test]
fn heartbeats_prevent_an_election() {
    let mut node = node_in_cluster_of(3);
    receive(&mut node, 2, 1, heartbeat());

    for _ in 0..100 {
        for _ in 0..HEARTBEAT_TICKS {
            assert_eq!(node.step(Input::Tick), []);
        }
        assert_eq!(
            receive(&mut node, 2, 1, heartbeat()),
            [send(2, 1, accepted(0))]
        );
    }
}

#[test]
fn a_candidate_follows_the_leader_of_its_term() {
    let mut node = candidate_in_cluster_of(3);
    receive(&mut node, 2, 1, heartbeat());
    receive(&mut node, 3, 1, GRANTED);

    assert!(!node.is_leader());
}

#[test]
fn old_heartbeats_do_not_prevent_an_election() {
    let mut node = restarted_node(state(5, None), &[]);
    let started_election = (0..TIMEOUT_TICKS.end).any(|_| {
        assert_eq!(
            receive(&mut node, 2, 4, heartbeat()),
            [send(2, 5, rejected(0))]
        );
        !node.step(Input::Tick).is_empty()
    });

    assert!(started_election);
}

#[test]
fn an_old_leader_steps_down_when_answered_with_a_higher_term() {
    let mut node = leader_in_cluster_of_three();
    receive(&mut node, 2, 2, rejected(0));

    assert!(!node.is_leader());
    assert_eq!(node.term(), term(2));
}

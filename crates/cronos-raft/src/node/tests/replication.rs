use super::support::*;
use crate::log::{Log, LogPosition};
use crate::node::{Node, NodeConfig};
use crate::protocol::{Input, Output};

#[test]
fn a_leader_stores_a_command_before_sending_it() {
    let mut leader = leader_in_cluster_of_three();
    let unconfirmed = append(LogPosition::default(), vec![noop(1), entry(1, "backup")], 0);

    assert_eq!(
        leader.step(Input::Proposed("backup")),
        [
            persist_entries(2, vec![entry(1, "backup")]),
            send(2, 1, unconfirmed.clone()),
            send(3, 1, unconfirmed),
        ]
    );
}

#[test]
fn only_a_leader_accepts_commands() {
    let mut follower = node_in_cluster_of(3);

    assert_eq!(
        follower.step(Input::Proposed("backup")),
        [Output::Rejected("backup")]
    );
    assert_eq!(follower.log(), &Log::new(vec![]));
}

#[test]
fn a_follower_stores_entries_before_accepting_them() {
    let mut follower = restarted_node(state(1, None), &[1]);

    assert_eq!(
        receive(
            &mut follower,
            2,
            1,
            append(position(1, 1), entries(&[1, 1]), 0)
        ),
        [
            persist_entries(2, entries(&[1, 1])),
            send(2, 1, accepted(3)),
        ]
    );
}

#[test]
fn an_old_append_does_not_shorten_the_log() {
    let mut follower = restarted_node(state(1, None), &[1, 1, 1]);

    assert_eq!(
        receive(
            &mut follower,
            2,
            1,
            append(position(1, 1), entries(&[1]), 0)
        ),
        [send(2, 1, accepted(2))]
    );
    assert_eq!(follower.log(), &Log::new(entries(&[1, 1, 1])));
}

#[test]
fn a_follower_rejects_entries_after_an_unknown_position() {
    let mut follower = restarted_node(state(3, None), &[1, 1, 2]);

    for previous in [position(3, 3), position(3, 9)] {
        assert_eq!(
            receive(&mut follower, 2, 3, append(previous, entries(&[3]), 0)),
            [send(2, 3, rejected(3))]
        );
    }
    assert_eq!(follower.log(), &Log::new(entries(&[1, 1, 2])));
}

#[test]
fn a_leader_stops_sending_accepted_entries() {
    let mut leader = leader_in_cluster_of_three();
    leader.step(Input::Proposed("backup"));
    receive(&mut leader, 2, 1, accepted(2));
    let (backup, report) = (entry(1, "backup"), entry(1, "report"));

    assert_eq!(
        leader.step(Input::Proposed("report"))[1..],
        [
            send(2, 1, append(position(1, 2), vec![report.clone()], 2)),
            send(
                3,
                1,
                append(LogPosition::default(), vec![noop(1), backup, report], 2)
            ),
        ]
    );
}

#[test]
fn a_leader_repairs_any_divergent_log() {
    let leader_terms = [1, 1, 1, 4, 4, 5, 5, 6, 6, 6];

    for follower_terms in [
        &[][..],
        &[1, 1, 1, 4, 4, 5, 5, 6, 6],
        &[1, 1, 1, 4],
        &[1, 1, 1, 4, 4, 5, 5, 6, 6, 6, 6],
        &[1, 1, 1, 4, 4, 5, 5, 6, 6, 6, 7, 7],
        &[1, 1, 1, 4, 4, 4, 4],
        &[1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 3],
    ] {
        let mut leader = restarted_node(state(7, None), &leader_terms);
        wait_for_election(&mut leader);
        let mut follower = Node::new(
            config(2, 3),
            state(7, None),
            Log::new(entries(follower_terms)),
        );

        receive(&mut leader, 3, 8, GRANTED);
        let mut in_transit = leader.step(Input::Proposed("backup"));
        while let Some(output) = in_transit.pop() {
            let Output::Send { to, message } = output else {
                continue;
            };
            let (receiver, from) = if to == id(1) {
                (&mut leader, id(2))
            } else if to == id(2) {
                (&mut follower, id(1))
            } else {
                continue;
            };
            in_transit.extend(receiver.step(Input::Received { from, message }));
        }

        assert_eq!(follower.log(), leader.log(), "{follower_terms:?}");
        assert_eq!(leader.log().last_position(), position(8, 12));
    }
}

#[test]
fn a_leader_sends_a_limited_number_of_entries_at_a_time() {
    let config = NodeConfig {
        max_entries_per_message: 2,
        ..config(1, 3)
    };
    let mut leader = Node::new(config, state(1, None), Log::new(entries(&[1, 1, 1])));
    wait_for_election(&mut leader);
    receive(&mut leader, 3, 2, GRANTED);

    let first = send(2, 2, append(LogPosition::default(), entries(&[1, 1]), 0));
    let second = send(
        2,
        2,
        append(position(1, 2), vec![entry(1, "command"), noop(2)], 0),
    );

    assert_eq!(receive(&mut leader, 2, 2, rejected(0)), [first]);
    assert_eq!(receive(&mut leader, 2, 2, accepted(2)), [second]);
    assert_eq!(receive(&mut leader, 2, 2, accepted(2)), []);
    assert_eq!(commits(&receive(&mut leader, 2, 2, accepted(4))).len(), 4);
}

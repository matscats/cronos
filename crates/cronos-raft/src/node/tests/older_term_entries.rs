use super::support::*;
use crate::log::{Log, LogIndex};
use crate::node::Node;
use crate::protocol::{Input, NodeId, Output};

fn server(number: u64, term: usize, log: &[usize]) -> Node<Command> {
    let peers = (1..=5).filter(|peer| *peer != number).map(id).collect();
    Node::new(
        id(number),
        peers,
        state(term, None),
        Log::new(entries(log)),
        number,
    )
}

fn leader_of_term_4() -> Node<Command> {
    let mut leader = server(1, 3, &[1, 2]);
    wait_for_election(&mut leader);
    receive(&mut leader, 2, 4, GRANTED);
    receive(&mut leader, 3, 4, GRANTED);
    assert!(leader.is_leader());
    leader
}

fn rival_in_term_5() -> Node<Command> {
    let mut rival = server(5, 4, &[1, 3]);
    wait_for_election(&mut rival);
    rival
}

fn commits(outputs: &[Output<Command>]) -> Vec<LogIndex> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::Committed { index, .. } => Some(*index),
            _ => None,
        })
        .collect()
}

fn exchange(first: &mut Node<Command>, second: &mut Node<Command>, between: [NodeId; 2]) {
    let [first_id, second_id] = between;
    let mut in_transit = first.step(Input::Proposed("report"));

    while let Some(output) = in_transit.pop() {
        match output {
            Output::Send { to, message } if to == first_id => {
                in_transit.extend(first.step(Input::Received {
                    from: second_id,
                    message,
                }));
            }
            Output::Send { to, message } if to == second_id => {
                in_transit.extend(second.step(Input::Received {
                    from: first_id,
                    message,
                }));
            }
            _ => {}
        }
    }
}

#[test]
fn an_old_entry_in_a_majority_is_not_committed_and_can_be_replaced() {
    let mut leader = leader_of_term_4();
    assert_eq!(commits(&receive(&mut leader, 2, 4, accepted(2))), []);
    assert_eq!(commits(&receive(&mut leader, 3, 4, accepted(2))), []);

    let mut second = server(2, 4, &[1, 2]);
    let mut third = server(3, 4, &[1, 2]);
    let mut rival = rival_in_term_5();
    for (number, voter) in [(2, &mut second), (3, &mut third)] {
        let answer = receive(voter, 5, 5, request_vote(position(3, 2)));
        assert_eq!(answer.last(), Some(&send(5, 5, GRANTED)));
        receive(&mut rival, number, 5, GRANTED);
    }
    assert!(rival.is_leader());

    exchange(&mut rival, &mut third, [id(5), id(3)]);
    assert_eq!(third.log(), rival.log());
    assert!(third.log().contains(position(3, 2)));
}

#[test]
fn an_entry_of_the_current_term_protects_the_old_ones() {
    let mut leader = leader_of_term_4();
    receive(&mut leader, 2, 4, accepted(3));
    assert_eq!(
        commits(&receive(&mut leader, 3, 4, accepted(3))),
        [1, 2, 3].map(LogIndex::new)
    );

    for number in [2, 3] {
        let mut voter = server(number, 4, &[1, 2, 4]);
        let answer = receive(&mut voter, 5, 5, request_vote(position(3, 2)));
        assert_eq!(answer.last(), Some(&send(5, 5, DENIED)));
    }
}

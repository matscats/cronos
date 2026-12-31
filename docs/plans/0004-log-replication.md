# Plan 0004: Raft log replication

- Status: In progress
- Phase: 4

## Goal

The leader replicates a log of commands to the other nodes. A command committed by a
majority is never lost or changed, and every node applies the same commands in the
same order.

Reference: sections 5.3, 5.4 and figures 2, 7 and 8 of
[In Search of an Understandable Consensus Algorithm](https://raft.github.io/raft.pdf).

## Scope

- A log of entries, replicated and repaired by the leader.
- Commitment by majority, and delivery of committed commands.
- The voting restriction that keeps committed entries safe.

Not included: snapshots and log compaction (phase 7), storing the log in the WAL
(phase 6), a real network (phase 5) and changing cluster members.

## Design

### Log

```rust
struct Entry<C> { term: Term, payload: Payload<C> }
enum Payload<C> { Noop, Command(C) }
```

`C` is the command type. Raft never looks inside it, so `cronos-raft` still knows
nothing about jobs. Phase 6 will use `LaunchEvent`.

`LogIndex` is a newtype, like `Term`. The first entry has index 1.

### New inputs and outputs

| Input | Meaning |
|---|---|
| `Proposed(C)` | Someone asks to add a command to the log |

| Output | Meaning |
|---|---|
| `PersistEntries { from, entries }` | Replace everything stored from this index on |
| `Committed { index, payload }` | Safe to apply. Includes `Noop`, so that indexes have no gaps |
| `Rejected(C)` | This node is not the leader |

As before, everything to persist comes before the messages that depend on it.

### Messages

| Before | Now carries |
|---|---|
| `RequestVote` | The index and term of the candidate's last entry |
| `Heartbeat` | Becomes `AppendEntries`: the position and term of the previous entry, new entries (none in a heartbeat) and the leader's commit index |
| `HeartbeatReply` | Becomes `AppendAccepted`, with how far the follower's log matches, or `AppendRejected`, with its last index |

### Repairing a log

```text
index       1   2   3   4
leader     t1  t1  t3  t3
follower   t1  t1  t2          the previous entry of 4 does not match

leader steps back until index 2 matches, then sends 3 and 4
follower   t1  t1  t3  t3      its uncommitted entry was replaced
```

## Semantics to get right

- A follower only accepts entries when the previous entry matches in index and term.
- A follower only removes entries that conflict. An old or repeated `AppendEntries` must
  not shorten its log.
- Followers report the index up to which their log matches, so repeated and reordered
  replies are harmless.
- A node only votes for a candidate whose log is at least as up to date as its own:
  higher last term, or the same last term and at least the same length.
- A leader never removes or changes entries of its own log.
- A leader only counts replicas to commit entries of its **own term**. Older entries are
  committed together with them (figure 8).
- A new leader adds a `Noop` entry, so that older entries do not wait for the next command.
- The commit index is not persisted. After a restart, a node delivers all committed
  commands again from the start, and the state is rebuilt from them.
- `Rejected` means the command was not added. An accepted command can still be lost if the
  leader fails before it is committed, so only `Committed` is a confirmation.

## Steps

- [x] 1. Model the log and its entries. *Rust: generics, slices.*
- [x] 2. Replicate entries and repair divergent logs.
- [x] 3. Commit by majority and deliver commands.
- [x] 4. Restrict votes to candidates with an up-to-date log.
- [x] 5. Propose commands in the simulator and check the new invariants under faults.
- [ ] 6. Reproduce figure 8, and break each rule to confirm that the simulator notices.

## Acceptance criteria

After every simulated step, in addition to the rules of phase 3:

- Two nodes never deliver different commands for the same index.
- Each node delivers indexes in order, without gaps.
- If two logs have an entry with the same index and term, they are equal up to it.
- Every new leader has all entries committed in earlier terms. With delayed votes, a node
  can win an old term after a newer one has already committed entries it does not have.

And also:

- Once faults stop, a new command is committed and delivered by every node.
- With two of three nodes down, nothing is committed.
- The simulator commits enough commands under faults for these checks to mean something.
- Each rule broken on purpose is detected, including the one from figure 8.
- `cronos-raft` still has no I/O and does not depend on `cronos-scheduling`.

## What we learned

To be filled in when the phase is done.

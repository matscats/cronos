# Plan 0005: Networking

- Status: Done
- Phase: 5

## Goal

Three separate processes elect a leader and replicate a log with gRPC. Any one of them
can be killed and restarted without losing a committed command.

## Scope

- A runtime that drives the Raft core with a real clock, network and disk.
- Storage of the term, the vote and the log in the WAL.
- An example program to watch a cluster work.

Not included: running jobs through the cluster (phase 6), snapshots, authentication,
encryption and changing cluster members.

The `cronos` program does not change in this phase.

### Moved from phase 6

Plan 0004 left storing the log for phase 6. It has to come now: a node that restarts
without remembering its vote can vote twice in a term, and we would have two leaders.
The simulator showed it.

## Design

### Crates

```text
cronos-node ----> cronos-scheduling
     |
     +----------> cronos-wal <---- cronos-cluster ----> cronos-raft
```

- `cronos-wal`: the current `wal` module, moved because two crates now need it.
- `cronos-cluster`: everything around the Raft core. Like the core, it is generic over
  the command and knows nothing about jobs. `cronos-node` will use it in phase 6.

### Modules of `cronos-cluster`

| Module | Responsibility |
|---|---|
| `transport` | Send messages to peers and receive theirs, see [ADR 0007](../adr/0007-grpc-between-nodes.md) |
| `storage` | Keep the Raft state and log in the WAL |
| `runtime` | The loop that connects the Raft core to the clock, transport and storage |

### Runtime loop

```text
tick (100 ms) ----+
message --------- +--> node.step(input) --> outputs, in order:
proposal ---------+                          Persist, PersistEntries --> storage, flushed
                                             Send --------------------> transport
                                             Committed ---------------> whoever uses the cluster
```

One task owns the node, so there are no locks. With 100 ms ticks, a heartbeat is sent
every 300 ms and an election starts after 1 to 2 seconds of silence.

### Transport

- One task per peer sends its messages in order, each with a time limit. The gRPC client
  connects when needed and reconnects after a failure.
- A failed message is dropped, not repeated.
- Generated types are converted to the types of the core at the edge.
- Each peer has a queue of limited size. When it is full, messages are dropped: Raft
  sends again, and old messages are useless anyway.
- A slow or dead peer never blocks the loop.

### Storage

The WAL only appends, so each output becomes one record:

```text
{"State":{"term":2,"voted_for":1}}
{"Entries":{"from":3,"entries":[...]}}      replaces everything from index 3 on
```

Reading all records in order rebuilds the state and the log.

### Limiting messages

Today a leader sends every entry a follower lacks in one message, and sends them all
again in each heartbeat until they are accepted. A node that was away for long would
receive one huge message. The core will send a limited number of entries at a time, and
the next ones as soon as those are accepted.

This is the change that plan 0004 anticipated: rules that were redundant become
necessary. The simulator must cover it.

## Semantics to get right

- Nothing is sent before the disk confirms what the message depends on.
- If the disk fails, the node stops. Continuing could break a promise already made.
- Each node uses a different seed, or their election timeouts would be the same.
- A command has a size limit, so that a full message always fits in what gRPC accepts (4 MB).
- An incomplete or invalid message is refused and does not stop the node.
- A message from an unknown node, or for another node, is refused.
- After the process pauses, missed ticks are not delivered in a burst, which would start
  useless elections.

## Steps

- [x] 1. Move the WAL to its own crate.
- [x] 2. Limit the entries per message, in the core and the simulator.
- [x] 3. Store the Raft state and log. *Rust: trait bounds.*
- [x] 4. Exchange messages with gRPC. *Rust: build scripts, async traits, channels.*
- [x] 5. Run the node: clock, storage and transport together. *Rust: `select!` over several sources.*
- [x] 6. Add the example and test real processes being killed.

## Example

`cargo run -p cronos-cluster --example replicated_log`, once per terminal with a
different node number. A line typed in the leader's terminal appears in all three.

## Acceptance criteria

- The simulator passes with limited messages, and detects the broken rules that were
  redundant in phase 4.
- A restarted node recovers its term, vote and log, including replaced entries.
- Three processes elect one leader and deliver the same commands in the same order.
- After the leader is killed with `kill -9`, the others elect a new one and accept commands.
- A node that was away catches up, even with more entries than fit in one message.
- After all three are killed and restarted, every committed command is still there.
- Invalid data sent to the port does not stop a node.
- `cronos-raft` still has no I/O and no Tokio. It gains only `serde`, to store its
  state and log.
- All existing tests pass, including the slow ones.

## What we learned

- The core needed no change to leave the simulator. The runtime only carries inputs and
  outputs, in the order the core returns them.
- `propose` is not a confirmation. Only `Committed` is, and a leader that fails may never
  answer.
- A restarted node delivers every committed command again, because the commit index is not
  stored. Whoever uses the cluster must rebuild its state from them.
- Limiting the number of entries was not enough to limit a message. Commands needed a
  maximum size too.
- Real processes covered what the simulator cannot: `kill -9`, a paused leader and a disk
  that refuses to write.
- Delivering missed ticks in a burst breaks no test. It is not unsafe, it only starts
  useless elections, so that rule has no test yet.

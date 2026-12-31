# Plan 0003: Raft leader election

- Status: Done
- Phase: 3

## Goal

Three simulated nodes elect one leader and replace it when it fails, even when
messages are lost, delayed, duplicated or reordered.

Reference: sections 5.1 and 5.2 and figure 2 of
[In Search of an Understandable Consensus Algorithm](https://raft.github.io/raft.pdf).

## Scope

- Split the project into a workspace.
- Terms, votes, election timeouts and heartbeats.
- A deterministic simulator, used only by tests.

Not included: replicating entries (phase 4), a real network (phase 5) and any change
to how Cronos runs jobs (phase 6).

## Design

### Workspace

| Crate | Contains | Kind |
|---|---|---|
| `cronos-scheduling` | `cron`, `job`, `launch`, `scheduler` | Pure |
| `cronos-raft` | Consensus | Pure |
| `cronos-node` | `daemon`, `executor`, `jobs_file`, `launch_log`, `wal`, `main` | I/O |

`cronos-scheduling` and `cronos-raft` do not depend on each other. The program is
still called `cronos`.

### Core

```rust
fn step(&mut self, input: Input) -> Vec<Output>
```

| Input | Meaning |
|---|---|
| `Tick` | A unit of time passed |
| `Received { from, message }` | A message arrived |

| Output | Meaning |
|---|---|
| `Persist(PersistentState)` | Save before handling the outputs that follow |
| `Send { to, message }` | Send a message |

Messages are `RequestVote`, `VoteReply`, `Heartbeat` and `HeartbeatReply`, all carrying the
sender's term. In phase 4, the last two become `AppendEntries` and its reply.

### Roles

```text
             timeout                majority of votes
Follower ---------------> Candidate ----------------> Leader
   ^                       |  ^  |                      |
   |                       |  +--+ timeout: new term    |
   +-----------------------+----------------------------+
          higher term, or a leader in the same term
```

### Simulator

It owns the nodes, a clock in ticks and the messages in transit. A seed decides every
delay, loss and crash, so running a seed again repeats the exact same history.

## Semantics to get right

- A node votes at most once per term, even after a restart.
- `term` and `voted_for` are persisted before any message that depends on them is sent.
- A higher term in any message makes a node a follower of that term.
- Messages from older terms never change a node's role or vote.
- Duplicate votes from the same node count once.
- Each election timeout is random, so that split votes do not repeat forever.
- An isolated leader still believes it leads until it hears a higher term. Being leader
  is therefore not enough to launch a job; phase 6 also requires a committed entry.

## Steps

- [x] 1. Split the project into a workspace. *Rust: workspaces, crate visibility.*
- [x] 2. Model terms, node identifiers and messages. *Rust: the newtype pattern.*
- [x] 3. Elect a leader. *Rust: enums as state machines.*
- [x] 4. Keep leadership with heartbeats, and step down.
- [x] 5. Build the simulator on a perfect network. *Rust: `BTreeMap`, seeded randomness.*
- [x] 6. Inject faults and check invariants over many seeds.

## Acceptance criteria

After every simulated step:

- There is at most one leader per term.
- No node votes for two candidates in the same term.
- No node's term goes back, including across restarts.

And also:

- Once faults stop, a leader is elected within a fixed number of ticks.
- When a leader crashes, the other two nodes elect a new one.
- With two of three nodes down, nobody becomes leader of a new term.
- A failing test prints the seed that reproduces it.
- Removing a rule on purpose, such as persisting the vote, makes the simulator fail.
- All existing tests pass after the split, and `cronos-raft` has no I/O or Tokio dependency.

## What we learned

- Newtypes such as `Term` and `NodeId` turn swapped arguments into compile errors.
- Data that belongs to one role lives inside that enum variant and disappears with it.
- Comparing the state before and after `step` guarantees, in one place, that it is
  persisted before messages are sent.
- A core without I/O runs unchanged in a simulator, and a seed makes any failure repeatable.
- Breaking a rule on purpose shows whether the tests prove anything. The simulator caught
  all eight rules we broke, including sending a message before persisting the vote.

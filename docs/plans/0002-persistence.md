# Plan 0002: Persistence

- Status: Done
- Phase: 2

## Goal

Cronos remembers its launches. After a crash or restart, it knows which ones
finished, which are uncertain, and never repeats one.

## Scope

- A write-ahead log (WAL) in a data directory: `cronos <jobs file> <data directory>`.
- Recovery on startup, including from an interrupted write.

Not included: compaction and snapshots (phase 7), retries, and a command to query the history.

## Design

```text
daemon --> launch_log --> wal      durable lines of text; knows nothing about jobs
                      --> launch   launch events and the history built from them; pure
       --> scheduler
       --> executor
```

### Events

| Event | Written |
|---|---|
| `Started { job, scheduled_time }` | Before the process starts |
| `Finished { job, scheduled_time, outcome }` | After it ends |

`outcome` is one of `Succeeded`, `Failed`, `CouldNotStart` or `Unknown`.
Replaying the events in order rebuilds the history. Raft will replicate these same events.

### Ownership

The main task is the only owner of the WAL and the history. Each launch runs in a Tokio
task that returns its result, and the main task waits for the clock and for those results
at the same time. See [ADR 0006](../adr/0006-use-tokio.md).

## Semantics to get right

- `Started` must be on disk before the process starts. Otherwise a crash could hide a launch.
- A launch with no `Finished` event is uncertain. On startup, it is reported, recorded as
  `Finished` with outcome `Unknown`, and not repeated.
- Times missed while Cronos was off are skipped.
- A job only starts at a time later than its last recorded launch, even if the clock goes back.
- Text after the last line break of the WAL is an interrupted write: it is discarded.
- An invalid record that ends with a line break is corruption: Cronos refuses to start.
- If the WAL cannot be written, Cronos stops with an error instead of launching unrecorded jobs.
- Two Cronos processes cannot use the same data directory.

## Steps

- [x] 1. Append to the WAL and recover from it. *Rust: files, `Read` and `Write`, `Drop`.*
- [x] 2. Model launch events and history. *Rust: enums with serde, `HashMap`.*
- [x] 3. Move to Tokio and return outcomes to the main task. *Rust: `async`, `select!`, `JoinSet`.*
- [x] 4. Record launches and recover on startup.
- [x] 5. Add end-to-end tests that kill and restart Cronos.

## Acceptance criteria

- Truncating a WAL at any byte recovers all complete records before the cut.
- Changing a byte in a record that is not the last one prevents startup.
- Killing Cronos during a job and restarting reports that launch as uncertain, once.
- Restarting never repeats a recorded launch.
- A second process on the same data directory fails with a clear error.
- `cargo test`, the slow tests and `cargo clippy` pass.

## What we learned

- A write is only safe after the disk confirms it, so `Started` is flushed before the job runs.
- Testing a cut at every byte and a change in every bit covers failures we would not think of.
- A struct that borrows needs a lifetime; a struct that owns its data does not.
- `select!` waits for the clock and for running jobs without blocking on either.
- A job is a separate process, so a heavy one does not block the event loop.

# 0006: Use Tokio from the persistence phase

- Status: Accepted
- Date: 2026-12-30

## Context

Cronos waits for the clock and for running jobs at the same time. Threads are enough
for that today, but phase 5 needs Tokio for networking, and moving later would mean
rewriting the main loop and the executor.

## Decision

Use Tokio now. Each launch is a task that waits for its process and returns the result
to the main task, which owns the WAL and the history.

The domain modules and the future Raft core stay synchronous and do not know Tokio.

## Alternatives

- **Threads and a channel until phase 5**: fewer new concepts now, but planned rework.

## Consequences

- We learn async Rust together with persistence.
- Jobs are separate processes, so heavy ones do not block the runtime.
- Our own blocking calls can. Flushing the WAL to disk needs care.

## Amendments

- 2026-12-30: the main task flushes the WAL with a plain blocking call. It runs outside
  the Tokio worker threads, so launch tasks continue, and it must wait for the disk
  before starting a job anyway.

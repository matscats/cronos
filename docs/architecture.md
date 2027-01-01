# Architecture

> Status: target design. So far, Cronos is a single-process cron with persistence. Separately,
> `cronos-cluster` replicates a log between processes with Raft and gRPC, but the cron does not
> use it yet.

## Overview

A fixed cluster of three nodes replicates a log using Raft. The cron state is
built by applying that log, and only the leader launches jobs.

```text
          +-------------- node --------------+
clock --> | scheduler --> Raft core --> log  | <--> other nodes
          |     ^             |              |
          |     +-- committed entries        |
          |     |                            |
          |     +--> executor (leader only)  |
          +----------------------------------+
```

## Components

- **Jobs**: what to run and when, loaded from a file. See [ADR 0004](adr/0004-jobs-in-toml.md).
- **Scheduler**: computes when each job is due.
- **Raft core**: orders commands across nodes. Pure state machine, see [ADR 0002](adr/0002-pure-consensus-core.md).
- **Storage**: persists data in a write-ahead log, see [ADR 0005](adr/0005-text-wal.md).
  Today it holds launch events; later, also the Raft term, vote and log.
- **Daemon**: runs the main loop and coordinates the other components.
- **Executor**: runs a job as an operating system process.

Module boundaries are described in [ADR 0003](adr/0003-module-boundaries.md).

## Launch protocol

1. The leader proposes `LaunchStarted { job, scheduled_time }`.
2. Once the entry is committed, the leader runs the job.
3. The leader proposes `LaunchFinished { job, scheduled_time, outcome }`.

## Guarantees and limits

- Consensus does not provide exactly-once execution. If a leader fails between
  steps 1 and 3, its successor cannot tell whether the job ran.
- By default, an uncertain launch is skipped, not repeated.
- A cluster of three nodes tolerates the loss of one.

## Out of scope for now

Dynamic membership, a user interface and multi-datacenter deployment.

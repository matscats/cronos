# Cronos documentation

Cronos is a distributed cron service written in Rust, built to learn the language.
It is inspired by [Distributed Periodic Scheduling with Cron](https://sre.google/sre-book/distributed-periodic-scheduling/).

## Document types

| Document | Question it answers | When it changes |
|---|---|---|
| [Architecture](architecture.md) | How does the system work? | Whenever the design changes |
| [ADRs](adr/) | Why did we decide this? | Never rewritten; amended with a dated note or superseded by a new ADR |
| [Plans](plans/) | What are we building now? | During the phase, then frozen |

## Workflow

1. Write the plan for the next phase only. Later phases stay as one line in the roadmap.
2. Record an ADR when a decision is costly to reverse or has real alternatives.
3. Implement the plan, checking off its steps.
4. When the acceptance criteria pass, update the architecture, fill in "What we learned" and mark the plan `Done`.

Plan statuses: `Draft`, `In progress`, `Done`.
ADR statuses: `Proposed`, `Accepted`, `Superseded by NNNN`.

## Tests

- **Unit tests** live next to the code they test.
- **Simulation tests** live in `crates/cronos-raft/tests/simulation` and run a whole cluster in memory.
- **End-to-end tests** live in `crates/cronos-node/tests/e2e` and run the real program.

```sh
cargo test                              # everything except slow tests
cargo test --test e2e -- --ignored      # slow tests, up to one minute
cargo test -p cronos-raft --test simulation -- --nocapture tells_the_story   # watch an election
cargo run -p cronos-cluster --example replicated_log 1   # one node; run 2 and 3 in other terminals
cargo run -- crates/cronos-node/tests/e2e/fixtures/heartbeat.toml data
```

## Roadmap

| Phase | Goal | Plan |
|---|---|---|
| 1 | Local cron: parse, schedule and run jobs | [0001](plans/0001-local-cron.md) |
| 2 | Persistence: write-ahead log and crash recovery | [0002](plans/0002-persistence.md) |
| 3 | Raft leader election, inside a deterministic simulator | [0003](plans/0003-leader-election.md) |
| 4 | Raft log replication | [0004](plans/0004-log-replication.md) |
| 5 | Networking with Tokio | [0005](plans/0005-networking.md) |
| 6 | Replicated cron with failover | |
| 7 | Extras: snapshots, `?` load spreading, metrics, chaos tests | |

## Decisions

- [0001: Use Raft for consensus](adr/0001-use-raft.md)
- [0002: Keep the consensus core free of I/O](adr/0002-pure-consensus-core.md)
- [0003: Separate pure modules and connect them at the edge](adr/0003-module-boundaries.md)
- [0004: Define jobs in a TOML file](adr/0004-jobs-in-toml.md)
- [0005: Store the WAL as checksummed lines of text](adr/0005-text-wal.md)
- [0006: Use Tokio from the persistence phase](adr/0006-use-tokio.md)
- [0007: Exchange Raft messages with gRPC](adr/0007-grpc-between-nodes.md)

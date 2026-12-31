# 0003: Separate pure modules and connect them at the edge

- Status: Accepted
- Date: 2026-12-30

## Context

Scheduling, consensus and I/O change for different reasons. We want low coupling
between them without adding structure before it is useful.

## Decision

- `cron` (scheduling) and, later, `raft` (consensus) are pure and do not know each other.
- The binary is the composition root. It connects them and owns all I/O.
- Start with one crate and split it into a workspace when Raft begins in phase 3:
  `cronos-cron`, `cronos-raft` and `cronos-node`.
- Create a trait only when there are at least two real implementations. Otherwise
  prefer plain data and parameters, such as passing the current time as an argument.

## Alternatives

- **A workspace from day one**: compiler-enforced boundaries, but little benefit with one module.
- **Domain, application and infrastructure layers per module**: familiar from web
  applications, but redundant when the core is already free of I/O.

## Consequences

- Until phase 3, only discipline and review keep `cron` independent of other modules.
- After the split, Cargo rejects circular and undeclared dependencies.

## Amendments

- 2026-12-30: `job` depends on `cron`, never the reverse. Both belong to the
  scheduling context, and neither may know about `raft`.
- 2026-12-30: the future `cronos-cron` crate will be named `cronos-scheduling`,
  because it will contain `cron`, `job` and `scheduler`.
- 2026-12-30: `JobsParser` is a deliberate exception to the two-implementations
  rule for traits. It isolates the file format and lets us learn traits.
- 2026-12-30: reading the jobs file moved from `job` to `jobs_file`. The domain
  modules are `cron`, `job`, `launch` and `scheduler`. The adapters are `jobs_file`,
  `wal` and `executor`. Adapters may depend on the domain, never the reverse.
- 2026-12-30: `daemon` is the application layer. It runs the main loop and coordinates
  the domain and the adapters. `main.rs` only reads arguments, builds the parts and
  reports errors.
- 2026-12-30: `launch_log` is an adapter that stores launch events in the WAL as JSON.

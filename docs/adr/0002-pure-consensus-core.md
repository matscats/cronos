# 0002: Keep the consensus core free of I/O

- Status: Accepted
- Date: 2026-12-30

## Context

Consensus bugs depend on rare timings of messages, crashes and timeouts. They are
very hard to reproduce when the protocol is mixed with real networks and clocks.

## Decision

The Raft core is a state machine that never touches the network, disk or clock:

```rust
fn step(&mut self, input: Input) -> Vec<Output>
```

Messages and clock ticks are inputs. Messages to send and data to persist are outputs.
Randomness, such as election timeouts, comes from a seeded source.

## Alternatives

- **Async tasks sharing state behind locks**: common, but hard to test deterministically.

## Consequences

- A simulator can drop, delay and reorder messages, and replay any failure from its seed.
- Async Rust can wait until phase 5.
- The caller must honor output ordering: persist state before sending messages that depend on it.

## Amendments

- 2026-12-30: Tokio arrives in phase 2, see [ADR 0006](0006-use-tokio.md). The
  consensus core itself stays synchronous.

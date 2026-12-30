# 0001: Use Raft for consensus

- Status: Accepted
- Date: 2026-12-30

## Context

Nodes must agree on which launches started and finished, even when one fails.
The article that inspired Cronos uses Paxos. This project's main goal is learning Rust.

## Decision

Implement Raft ourselves, following the extended version of
*In Search of an Understandable Consensus Algorithm*.

## Alternatives

- **Multi-Paxos**: closer to the article, but leaves more protocol details to the implementer.
- **An existing Raft library**: faster to adopt, but removes much of what we want to learn.

## Consequences

- We have a detailed specification and other implementations to compare against.
- We own the correctness of the implementation, so it needs thorough simulation tests.

# 0007: Exchange Raft messages with gRPC

- Status: Accepted
- Date: 2026-12-30

## Context

Nodes run in separate processes and must exchange Raft messages. Raft already handles
messages that are lost, delayed, repeated or reordered, so the network does not have to.

## Decision

Use gRPC, with `tonic`. Every node is a server and also a client of each peer. There is
one operation, which hands over a message and returns nothing useful:

```proto
service Raft {
  rpc Deliver(Envelope) returns (Delivered);
}
```

Raft answers, such as a vote, travel as another `Deliver` in the opposite direction.
This keeps the core as it is: messages go in and messages come out.

The `.proto` file is the contract. It is compiled by `protox`, written in Rust, so nobody
has to install `protoc`. Generated types stay inside the transport and are converted to
the types of the Raft core. Commands travel as bytes.

## Alternatives

- **One operation per Raft request, with its answer as the response**: closer to the
  paper, but the core would have to match answers to requests.
- **Lines of JSON over plain TCP**: no code generation and readable traffic, but we would
  write framing, reconnection and size limits ourselves.
- **HTTP with JSON**: familiar, but without a contract or generated code.

## Consequences

- Connection, reconnection, framing and message size limits come from the library.
- More dependencies and longer builds, only in `cronos-cluster`.
- Fields can be added to the contract without breaking older nodes.
- **There is no authentication or encryption.** Anyone who reaches the port can pretend
  to be a node, stop the cluster from working or insert commands into its log. Only use it
  on a trusted network. `tonic` supports TLS, which can be added later.

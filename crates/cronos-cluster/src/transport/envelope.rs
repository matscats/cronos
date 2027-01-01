use cronos_raft::log::{Entry, LogIndex, LogPosition, Payload};
use cronos_raft::protocol::{Message, MessageKind, NodeId, Term};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::error::InvalidEnvelope;
use super::proto;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Envelope<C> {
    pub(super) from: NodeId,
    pub(super) to: NodeId,
    pub(super) message: Message<C>,
}

impl<C: Serialize> From<Envelope<C>> for proto::Envelope {
    fn from(envelope: Envelope<C>) -> Self {
        Self {
            from: envelope.from.get(),
            to: envelope.to.get(),
            term: envelope.message.term.get(),
            kind: Some(encode_kind(envelope.message.kind)),
        }
    }
}

impl<C: DeserializeOwned> TryFrom<proto::Envelope> for Envelope<C> {
    type Error = InvalidEnvelope;

    fn try_from(envelope: proto::Envelope) -> Result<Self, Self::Error> {
        let kind = envelope.kind.ok_or(InvalidEnvelope::MissingField("kind"))?;

        Ok(Self {
            from: NodeId::new(envelope.from),
            to: NodeId::new(envelope.to),
            message: Message {
                term: Term::new(envelope.term),
                kind: decode_kind(kind)?,
            },
        })
    }
}

fn encode_kind<C: Serialize>(kind: MessageKind<C>) -> proto::envelope::Kind {
    use proto::envelope::Kind;

    match kind {
        MessageKind::RequestVote { last_entry } => Kind::RequestVote(proto::RequestVote {
            last_entry: Some(encode_position(last_entry)),
        }),
        MessageKind::VoteReply { granted } => Kind::VoteReply(proto::VoteReply { granted }),
        MessageKind::AppendEntries {
            previous,
            entries,
            commit_index,
        } => Kind::AppendEntries(proto::AppendEntries {
            previous: Some(encode_position(previous)),
            entries: entries.into_iter().map(encode_entry).collect(),
            commit_index: encode_index(commit_index),
        }),
        MessageKind::AppendAccepted { matched } => Kind::AppendAccepted(proto::AppendAccepted {
            matched: encode_index(matched),
        }),
        MessageKind::AppendRejected { last_index } => Kind::AppendRejected(proto::AppendRejected {
            last_index: encode_index(last_index),
        }),
    }
}

fn decode_kind<C: DeserializeOwned>(
    kind: proto::envelope::Kind,
) -> Result<MessageKind<C>, InvalidEnvelope> {
    use proto::envelope::Kind;

    Ok(match kind {
        Kind::RequestVote(request) => MessageKind::RequestVote {
            last_entry: decode_position(request.last_entry, "last_entry")?,
        },
        Kind::VoteReply(reply) => MessageKind::VoteReply {
            granted: reply.granted,
        },
        Kind::AppendEntries(append) => MessageKind::AppendEntries {
            previous: decode_position(append.previous, "previous")?,
            entries: append
                .entries
                .into_iter()
                .map(decode_entry)
                .collect::<Result<_, _>>()?,
            commit_index: decode_index(append.commit_index),
        },
        Kind::AppendAccepted(accepted) => MessageKind::AppendAccepted {
            matched: decode_index(accepted.matched),
        },
        Kind::AppendRejected(rejected) => MessageKind::AppendRejected {
            last_index: decode_index(rejected.last_index),
        },
    })
}

fn encode_entry<C: Serialize>(entry: Entry<C>) -> proto::Entry {
    let payload = match entry.payload {
        Payload::Noop => proto::entry::Payload::Noop(proto::Noop {}),
        Payload::Command(command) => proto::entry::Payload::Command(
            serde_json::to_vec(&command).expect("a command always fits in JSON"),
        ),
    };

    proto::Entry {
        term: entry.term.get(),
        payload: Some(payload),
    }
}

fn decode_entry<C: DeserializeOwned>(entry: proto::Entry) -> Result<Entry<C>, InvalidEnvelope> {
    let payload = match entry.payload {
        None => return Err(InvalidEnvelope::MissingField("payload")),
        Some(proto::entry::Payload::Noop(_)) => Payload::Noop,
        Some(proto::entry::Payload::Command(bytes)) => Payload::Command(
            serde_json::from_slice(&bytes)
                .map_err(|error| InvalidEnvelope::InvalidCommand(error.to_string()))?,
        ),
    };

    Ok(Entry {
        term: Term::new(entry.term),
        payload,
    })
}

fn encode_position(position: LogPosition) -> proto::Position {
    proto::Position {
        term: position.term.get(),
        index: encode_index(position.index),
    }
}

fn decode_position(
    position: Option<proto::Position>,
    field: &'static str,
) -> Result<LogPosition, InvalidEnvelope> {
    let position = position.ok_or(InvalidEnvelope::MissingField(field))?;

    Ok(LogPosition {
        term: Term::new(position.term),
        index: decode_index(position.index),
    })
}

fn encode_index(index: LogIndex) -> u64 {
    index.get() as u64
}

fn decode_index(index: u64) -> LogIndex {
    LogIndex::new(index as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope(kind: MessageKind<String>) -> Envelope<String> {
        Envelope {
            from: NodeId::new(1),
            to: NodeId::new(2),
            message: Message {
                term: Term::new(7),
                kind,
            },
        }
    }

    #[test]
    fn every_message_survives_the_trip() {
        let position = LogPosition {
            term: Term::new(3),
            index: LogIndex::new(9),
        };
        let entry = |payload| Entry {
            term: Term::new(4),
            payload,
        };

        for kind in [
            MessageKind::RequestVote {
                last_entry: position,
            },
            MessageKind::VoteReply { granted: true },
            MessageKind::VoteReply { granted: false },
            MessageKind::AppendEntries {
                previous: position,
                entries: vec![
                    entry(Payload::Noop),
                    entry(Payload::Command("backup".to_string())),
                ],
                commit_index: LogIndex::new(8),
            },
            MessageKind::AppendAccepted {
                matched: LogIndex::new(10),
            },
            MessageKind::AppendRejected {
                last_index: LogIndex::new(5),
            },
        ] {
            let sent = envelope(kind);
            let received = Envelope::try_from(proto::Envelope::from(sent.clone()));

            assert_eq!(received, Ok(sent));
        }
    }

    #[test]
    fn refuses_incomplete_messages() {
        let valid = proto::Envelope::from(envelope(MessageKind::VoteReply { granted: true }));
        let entry = |payload| {
            proto::envelope::Kind::AppendEntries(proto::AppendEntries {
                previous: Some(proto::Position::default()),
                entries: vec![proto::Entry { term: 1, payload }],
                commit_index: 0,
            })
        };
        let invalid_command = proto::entry::Payload::Command(b"not json".to_vec());

        for kind in [
            None,
            Some(proto::envelope::Kind::RequestVote(
                proto::RequestVote::default(),
            )),
            Some(entry(None)),
            Some(entry(Some(invalid_command))),
        ] {
            let incomplete = proto::Envelope {
                kind,
                ..valid.clone()
            };

            assert!(Envelope::<String>::try_from(incomplete).is_err());
        }
    }
}

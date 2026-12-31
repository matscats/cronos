use cronos_raft::protocol::MessageKind;

pub fn describe<C>(kind: &MessageKind<C>) -> String {
    match kind {
        MessageKind::RequestVote { .. } => "asks for a vote".to_string(),
        MessageKind::VoteReply { granted: true } => "grants its vote".to_string(),
        MessageKind::VoteReply { granted: false } => "denies its vote".to_string(),
        MessageKind::AppendEntries { entries, .. } if entries.is_empty() => "heartbeat".to_string(),
        MessageKind::AppendEntries {
            previous, entries, ..
        } => {
            format!("sends {} entries after {}", entries.len(), previous.index)
        }
        MessageKind::AppendAccepted { matched } => format!("matches up to {matched}"),
        MessageKind::AppendRejected { last_index } => format!("rejects, ends at {last_index}"),
    }
}

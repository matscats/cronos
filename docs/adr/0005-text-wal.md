# 0005: Store the WAL as checksummed lines of text

- Status: Accepted
- Date: 2026-12-30

## Context

A crash can interrupt a write, and disks can corrupt data. On startup we must tell
an interrupted last record from corruption in the middle of the file.

## Decision

Each record is one line: a CRC32 checksum, a space and a JSON value.

```text
<crc32 in hex> {"Started":{"job":"backup","scheduled_time":"2027-01-01T10:00:00Z"}}
```

Every append is flushed to disk before Cronos acts on it.

## Alternatives

- **Binary records with a length prefix**: smaller and faster, but unreadable, and a
  corrupted length in the middle can look like an interrupted write at the end.
- **SQLite**: robust and complete, but hides what we want to learn.

## Consequences

- The log can be inspected with `cat`, and line breaks always separate records.
- Records are larger and slower to read, which does not matter at cron volumes.
- If the last record is damaged after being written, it looks like an interrupted write
  and is discarded.
- CRC32 detects accidents, not deliberate changes.
- The file grows forever until snapshots arrive in phase 7.

## Amendments

- 2026-12-30: only text without a final line break counts as an interrupted write.
  A damaged last record that still ends with a line break is corruption and prevents
  startup. Otherwise, damage to the line break between the last two records would
  silently discard both.

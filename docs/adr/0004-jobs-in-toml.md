# 0004: Define jobs in a TOML file

- Status: Accepted
- Date: 2026-12-30

## Context

Jobs need a schedule, a command and a stable identity. Later, the replicated log
will use that identity to record launches.

## Decision

Read jobs from a TOML file. Each job has a unique `name`, a `schedule` and a
`command` given as a list of the program and its arguments. Unknown keys are errors.

## Alternatives

- **Classic crontab format**: familiar and needs no dependency, but jobs have no
  name and the command needs a shell to split its arguments.

## Consequences

- We depend on `serde` and `toml`.
- Existing crontab files must be converted.
- Pipes and other shell features need an explicit shell, such as `["sh", "-c", "a | b"]`.
- Renaming a job makes it a different job.

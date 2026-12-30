# Plan 0001: Local cron

- Status: Done
- Phase: 1

## Goal

A single-process program that reads cron jobs from a file and runs them on time.

## Scope

- Five fields: minute, hour, day of month, month, day of week.
- Syntax: `*`, values, ranges (`1-5`), lists (`1,3,5`) and steps (`*/15`, `10-30/5`).
- Times are in UTC.

Not included: month and weekday names, `@daily` style aliases, `?`, time zones,
persistence and networking.

## Steps

- [x] 1. Create the Cargo project. *Rust: crates, modules, tests.*
- [x] 2. Model and parse a cron expression. *Rust: structs, enums, `Result`, `FromStr`.*
- [x] 3. Compute the next run after a given time. *Rust: borrowing, iterators, external crates.*
- [x] 4. Load jobs from a file. *Rust: ownership, `String` and `&str`, error conversion.*
- [x] 5. Run due jobs as processes. *Rust: `std::process`, threads.*

## Semantics to get right

- When day of month and day of week are both restricted, a job runs if **either** matches.
  A field that covers every value, such as `*` or `1-31`, is not restricted.
- Both `0` and `7` mean Sunday.
- An expression that never matches, such as `0 0 31 2 *`, must not loop forever.
- A job may start again while its previous run is still going.
- A run that is at least one minute late, for example after the computer sleeps, is skipped.

## Acceptance criteria

- Valid and invalid expressions are covered by tests, and errors name the bad field.
- Next-run tests cover month ends, leap years and year changes.
- A job scheduled with `* * * * *` runs once per minute.
- `cargo test` and `cargo clippy` pass without warnings.

## What we learned

- Private fields plus a fallible constructor keep invalid values from existing.
- Iterators are lazy, so searching for the next run stops at the first match.
- Passing the current time as a parameter makes time-dependent code easy to test.
- A closure that outlives its function, such as a thread, must own its data (`move`).
- Waiting in short sleeps lets the program notice a suspended computer or a changed clock.

# flux-keeper

Health-check bookkeeping driven by the caller's clock: checks report ok
or failure, consecutive failures escalate `Warning → Critical` at a
configured limit, and silence longer than a timeout escalates to
`Critical` on `tick`. No clock, no threads, no probing — it records
reports, it does not make them.

```toml
[dependencies]
flux-keeper = "0.2.1"
```

## Why it exists

Which watched things are healthy, which are degrading, and which have
gone silent? `Keeper` is the state machine behind that question, split
from whatever does the actual pinging so the logic is testable without
time or I/O. It is not a monitoring system: no network checks, no
alerting transport, no persistence. For task state use
[flux-ephemeral](https://github.com/SuperInstance/flux-ephemeral); for
worker counts use
[flux-autoscale](https://github.com/SuperInstance/flux-autoscale).

## Theory

Each check has a status in `{Unknown, Ok, Warning, Critical}`, a
consecutive-failure count, and `seen`, the time of the last good report
(or of the first `tick` that observed it, for a check that never
reported). Transitions:

- `report_ok(id, now)`: status `Ok`, failures reset to 0,
  `seen = max(seen, now)` — a backwards clock never moves `seen` back.
- `report_failure(id, now)`: failures increment (saturating); status is
  `Critical` if failures `>= max_failures` or the check was already
  `Critical`, else `Warning`. Note `max_failures = 0` makes the first
  failure critical, and a failure report does *not* update `seen`, so a
  check failing loudly still times out on schedule. Every failure
  appends an alert.
- `tick(now)`: any check with `now - seen > timeout` (strictly greater;
  exactly at the timeout is still alive) and not already `Critical`
  becomes `Critical` and produces an alert, returned and stored.
  `tick` also sets `running = true`, permanently.
- Unknown ids are silent no-ops everywhere. Re-adding an id replaces
  the check wholesale. `interval` is stored and returned but never
  enforced.

`is_healthy()` is true iff every check is `Ok` or `Warning` — vacuously
true with no checks, and false for a never-reported (`Unknown`) check.
Alerts are kept in a 1000-entry ring (oldest dropped);
`alert_count()` counts all alerts ever, including dropped ones. All
operations are O(checks).

## Worked example

A check with timeout 300 last heard from at t=100 is alive at t=400
(exactly 300 later) and critical at t=401.

```rust
use flux_keeper::{CheckStatus, Keeper};

let mut keeper = Keeper::new();
keeper.add_check(1, "ping", 60, 300, 3);
keeper.report_ok(1, 100);
assert!(keeper.is_healthy());
assert_eq!(keeper.tick(400).len(), 0); // exactly at timeout: alive
assert_eq!(keeper.tick(401).len(), 1); // strictly past: critical
assert_eq!(keeper.get_status(1).unwrap().status(), CheckStatus::Critical);
assert!(!keeper.is_healthy());
keeper.report_ok(1, 402); // recovery is immediate
assert!(keeper.is_healthy());
```

## API guide

`Keeper::new()` / `Default`; `add_check(id, name, interval, timeout,
max_failures)`; `report_ok` / `report_failure(id, now)`;
`tick(now) -> Vec<String>` new alerts; `get_status(id) ->
Option<&HealthCheck>` with `id()`, `name()`, `status()`, `interval()`,
`consecutive_failures()`; `is_healthy()`, `critical_count()`,
`check_ids()`, `remove_check(id)`, `reset(id)` (back to `Unknown`,
failures and `seen` cleared), `alerts()` oldest-first, `alert_count()`,
`running()`. Nothing returns `Result`; misuse is a silent no-op, which
callers must know (above).

## Honest limitations

- It probes nothing and alerts nobody: reports and alert strings are
  the caller's to produce and deliver.
- `interval` is unenforced metadata.
- Silent no-ops on unknown ids hide caller bugs.
- Alert history is capped at 1000 with no persistence.
- Times are bare `u64`; unit and epoch are the caller's convention.

## Not this? Look next

- Need per-task TTL/budget state? Use
  [flux-ephemeral](https://github.com/SuperInstance/flux-ephemeral).
- Need a threshold over a metric stream rather than discrete checks?
  Use [plato-threshold](https://github.com/SuperInstance/plato-threshold).
- Need real uptime monitoring? Use a monitoring service; this is the
  embeddable state machine only.

## Goes with

Recipe: host probes each service on its own schedule → `report_ok` /
`report_failure` → `tick(now)` on the same clock → deliver returned
alerts → gate work on `is_healthy()`. Companions:
[flux-autoscale](https://github.com/SuperInstance/flux-autoscale)
(scale only healthy capacity) and
[flux-ephemeral](https://github.com/SuperInstance/flux-ephemeral)
(tasks on the healthy workers). Handoff types: `u32` check ids, `u64`
caller time, `Vec<String>` alerts.

## Help improve / expand

- Add `try_report_ok` returning `bool` for unknown ids (additive);
  invariant: existing silent behaviour unchanged.
- Enforce `interval` as a minimum reporting cadence warning; done when
  a test pins the exact boundary.
- A report sequence where `seen` moves backwards, or a timeout fires
  at exactly `timeout`, falsifies the theory — submit it.

## References

- Beyer, B. et al. (2016). *Site Reliability Engineering*. O'Reilly.
  Ch. 6, Monitoring Distributed Systems. (Liveness vs. health, alert
  fatigue — why alerts here are data, not pages.)

MIT. Zero dependencies.

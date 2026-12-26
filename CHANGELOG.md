# Changelog

## 0.2.0

- A timed-out check is critical, so `is_healthy` is false.
- A check that never reports times out, counted from the first `tick`. Until it reports it is not healthy.
- `add_check` with an id in use replaces the check.
- `HealthCheck` is public with accessors; `alerts()` returns the last 1000.
- No panic on large times. Unused `rand` dependency removed.

# flux-keeper

Health monitoring and watchdog: the guardian of agent uptime. You give it the time; it has no clock and no threads.

```rust
use flux_keeper::Keeper;

let mut keeper = Keeper::new();
keeper.add_check(1, "ping", 60, 300, 3);
keeper.report_ok(1, 100);
assert!(keeper.is_healthy());
assert_eq!(keeper.tick(500).len(), 1); // nothing heard for 400s
assert!(!keeper.is_healthy());
```


## Install

```bash
cargo add flux-keeper
```

## Version history

| Version | Released | Changes |
|---|---|---|
| 0.2.0 | see crates.io | See CHANGELOG.md |
| 0.1.0 | see crates.io | First release |

## License

MIT

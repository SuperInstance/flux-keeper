use flux_keeper::{CheckStatus, Keeper};
#[test]
fn failure_does_not_refresh_seen() {
    let mut k = Keeper::new();
    k.add_check(1, "x", 60, 300, 10);
    k.report_ok(1, 100);
    k.report_failure(1, 350);
    assert_eq!(k.tick(401).len(), 1); // timed out from last ok, not failure
}
#[test]
fn max_failures_zero_and_vacuous_health() {
    assert!(Keeper::new().is_healthy());
    let mut k = Keeper::new();
    k.add_check(1, "x", 60, 300, 0);
    k.report_failure(1, 0);
    assert_eq!(k.get_status(1).unwrap().status(), CheckStatus::Critical);
}
#[test]
fn backwards_clock_and_unknown_ids() {
    let mut k = Keeper::new();
    k.add_check(1, "x", 60, 300, 3);
    k.report_ok(1, 500);
    k.report_ok(1, 100); // must not move seen back
    assert_eq!(k.tick(800).len(), 0);
    k.report_ok(99, 0);
    k.report_failure(99, 0); // silent no-ops
    assert_eq!(k.alert_count(), 0);
}

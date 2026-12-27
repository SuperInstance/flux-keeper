#![doc = include_str!("../README.md")]
//! Health checks with failure limits and timeouts, driven by your clock.

#[derive(Clone, Debug, PartialEq)]
pub enum CheckStatus {
    Ok,
    Warning,
    Critical,
    Unknown,
}
/// One watched thing.
pub struct HealthCheck {
    id: u32,
    name: String,
    status: CheckStatus,
    /// Time of the last good report, or of the first `tick` before any report.
    seen: Option<u64>,
    interval: u64,
    timeout: u64,
    consecutive_failures: u32,
    max_failures: u32,
}

impl HealthCheck {
    pub fn id(&self) -> u32 {
        self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn status(&self) -> CheckStatus {
        self.status.clone()
    }
    /// The expected reporting interval, as given to `add_check`. Not enforced.
    pub fn interval(&self) -> u64 {
        self.interval
    }
    pub fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }
}

/// Alerts kept; older ones are dropped, `alert_count` still counts them.
const MAX_ALERTS: usize = 1000;

pub struct Keeper {
    checks: Vec<HealthCheck>,
    alerts: std::collections::VecDeque<String>,
    total_alerts: usize,
    running: bool,
}

impl Default for Keeper {
    fn default() -> Self {
        Self::new()
    }
}

impl Keeper {
    pub fn new() -> Self {
        Self {
            checks: Vec::new(),
            alerts: Default::default(),
            total_alerts: 0,
            running: false,
        }
    }
    pub fn running(&self) -> bool {
        self.running
    }
    /// Watch something. A check with an id that is in use replaces the old one.
    pub fn add_check(
        &mut self,
        id: u32,
        name: &str,
        interval: u64,
        timeout: u64,
        max_failures: u32,
    ) {
        self.remove_check(id);
        self.checks.push(HealthCheck {
            id,
            name: name.to_string(),
            status: CheckStatus::Unknown,
            seen: None,
            interval,
            timeout,
            consecutive_failures: 0,
            max_failures,
        });
    }
    pub fn report_ok(&mut self, id: u32, now: u64) {
        if let Some(c) = self.checks.iter_mut().find(|c| c.id == id) {
            c.status = CheckStatus::Ok;
            c.seen = Some(c.seen.map_or(now, |t| t.max(now)));
            c.consecutive_failures = 0;
        }
    }
    pub fn report_failure(&mut self, id: u32, now: u64) {
        if let Some(c) = self.checks.iter_mut().find(|c| c.id == id) {
            c.consecutive_failures = c.consecutive_failures.saturating_add(1);
            // a check that already timed out stays critical until a good report
            c.status =
                if c.consecutive_failures >= c.max_failures || c.status == CheckStatus::Critical {
                    CheckStatus::Critical
                } else {
                    CheckStatus::Warning
                };
            let msg = format!(
                "[{}] {} failure #{} (max {})",
                now, c.name, c.consecutive_failures, c.max_failures
            );
            self.alert(msg);
        }
    }
    /// Time out every check without a good report for more than `timeout`.
    /// A check that never reported is timed from the first `tick` that saw it.
    pub fn tick(&mut self, now: u64) -> Vec<String> {
        self.running = true;
        let mut new_alerts = Vec::new();
        for c in &mut self.checks {
            let seen = *c.seen.get_or_insert(now);
            if now.saturating_sub(seen) > c.timeout && c.status != CheckStatus::Critical {
                c.status = CheckStatus::Critical;
                new_alerts.push(format!(
                    "[{}] {} timeout after {}s",
                    now,
                    c.name,
                    now - seen
                ));
            }
        }
        for msg in &new_alerts {
            self.alert(msg.clone());
        }
        new_alerts
    }
    fn alert(&mut self, msg: String) {
        if self.alerts.len() == MAX_ALERTS {
            self.alerts.pop_front();
        }
        self.alerts.push_back(msg);
        self.total_alerts = self.total_alerts.saturating_add(1);
    }
    /// The most recent alerts, oldest first.
    pub fn alerts(&self) -> impl Iterator<Item = &str> {
        self.alerts.iter().map(String::as_str)
    }
    pub fn get_status(&self, id: u32) -> Option<&HealthCheck> {
        self.checks.iter().find(|c| c.id == id)
    }
    /// True if every check reported good or is still below its failure limit,
    /// as of the last report or `tick`. A check not heard from is not healthy.
    /// With no checks there is nothing unhealthy.
    pub fn is_healthy(&self) -> bool {
        self.checks
            .iter()
            .all(|c| matches!(c.status, CheckStatus::Ok | CheckStatus::Warning))
    }
    pub fn critical_count(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.status == CheckStatus::Critical)
            .count()
    }
    pub fn check_ids(&self) -> Vec<u32> {
        self.checks.iter().map(|c| c.id).collect()
    }
    pub fn remove_check(&mut self, id: u32) {
        self.checks.retain(|c| c.id != id);
    }
    pub fn reset(&mut self, id: u32) {
        if let Some(c) = self.checks.iter_mut().find(|c| c.id == id) {
            c.status = CheckStatus::Unknown;
            c.consecutive_failures = 0;
            c.seen = None;
        }
    }
    pub fn alert_count(&self) -> usize {
        self.total_alerts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_new() {
        let k = Keeper::new();
        assert!(!k.running());
        assert_eq!(k.check_ids().len(), 0);
    }
    #[test]
    fn test_add_check() {
        let mut k = Keeper::new();
        k.add_check(1, "ping", 60, 300, 3);
        assert_eq!(k.check_ids().len(), 1);
    }
    #[test]
    fn test_report_ok() {
        let mut k = Keeper::new();
        k.add_check(1, "ping", 60, 300, 3);
        k.report_ok(1, 100);
        assert_eq!(k.get_status(1).unwrap().status, CheckStatus::Ok);
    }
    #[test]
    fn test_report_failure_warning() {
        let mut k = Keeper::new();
        k.add_check(1, "ping", 60, 300, 3);
        k.report_failure(1, 100);
        assert_eq!(k.get_status(1).unwrap().status, CheckStatus::Warning);
    }
    #[test]
    fn test_report_failure_critical() {
        let mut k = Keeper::new();
        k.add_check(1, "ping", 60, 300, 3);
        for _ in 0..3 {
            k.report_failure(1, 100);
        }
        assert_eq!(k.get_status(1).unwrap().status, CheckStatus::Critical);
        assert!(!k.is_healthy());
    }
    #[test]
    fn test_healthy() {
        let k = Keeper::new();
        assert!(k.is_healthy());
    }
    #[test]
    fn test_critical_count() {
        let mut k = Keeper::new();
        k.add_check(1, "a", 60, 300, 1);
        k.add_check(2, "b", 60, 300, 1);
        k.report_failure(1, 100);
        assert_eq!(k.critical_count(), 1);
    }
    #[test]
    fn test_remove_check() {
        let mut k = Keeper::new();
        k.add_check(1, "ping", 60, 300, 3);
        k.remove_check(1);
        assert_eq!(k.check_ids().len(), 0);
    }
    #[test]
    fn test_reset() {
        let mut k = Keeper::new();
        k.add_check(1, "ping", 60, 300, 3);
        k.report_failure(1, 100);
        k.reset(1);
        assert_eq!(k.get_status(1).unwrap().consecutive_failures, 0);
    }
    #[test]
    fn test_timeout() {
        let mut k = Keeper::new();
        k.add_check(1, "ping", 60, 300, 3);
        k.report_ok(1, 100);
        let a = k.tick(500);
        assert_eq!(a.len(), 1);
    }
    #[test]
    fn test_alerts() {
        let mut k = Keeper::new();
        k.add_check(1, "ping", 60, 300, 3);
        k.report_failure(1, 100);
        assert_eq!(k.alert_count(), 1);
    }
    #[test]
    fn test_ok_resets_failures() {
        let mut k = Keeper::new();
        k.add_check(1, "p", 60, 300, 3);
        k.report_failure(1, 100);
        k.report_ok(1, 200);
        assert_eq!(k.get_status(1).unwrap().consecutive_failures, 0);
    }
    #[test]
    fn timeout_is_unhealthy() {
        let mut k = Keeper::new();
        k.add_check(1, "p", 1, 60, 3);
        k.report_ok(1, 1000);
        assert!(k.is_healthy());
        assert_eq!(k.tick(100_000).len(), 1);
        assert!(!k.is_healthy());
        k.report_failure(1, 100_001);
        assert!(!k.is_healthy());
    }
    #[test]
    fn never_reporting_times_out() {
        let mut k = Keeper::new();
        k.add_check(1, "p", 1, 60, 3);
        assert!(!k.is_healthy());
        assert!(k.tick(10).is_empty());
        assert_eq!(k.tick(71).len(), 1);
        assert_eq!(k.get_status(1).unwrap().status(), CheckStatus::Critical);
    }
    #[test]
    fn no_overflow_and_bounded() {
        let mut k = Keeper::new();
        k.add_check(1, "p", 1, u64::MAX, 3);
        k.report_ok(1, u64::MAX);
        k.tick(u64::MAX);
        for i in 0..1500 {
            k.report_failure(1, i);
        }
        assert_eq!(k.alerts().count(), 1000);
        assert_eq!(k.alert_count(), 1500);
    }
}

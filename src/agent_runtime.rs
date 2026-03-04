//! Agent Runtime — runtime safety mechanisms for agent execution.
//!
//! Provides:
//! - Dead man's switch (heartbeat monitoring)
//! - Human checkpoint pausing
//! - Resource budget tracking with enforcement
//! - Runtime trust score tracking between agent pairs
//!
//! Not all safety can be checked at compile time. Runtime safety ensures agents
//! don't run forever, don't consume unbounded resources, and can be paused for
//! human review. Trust scores let agents build and adjust reputation with each
//! other at runtime.

use std::time::{Duration, Instant};

use crate::agent_safety_pass::TrustScoreRegistry;

// ── StepAction ──────────────────────────────────────────────────────────────

/// Action to take before executing an agent step.
#[derive(Debug, Clone, PartialEq)]
pub enum StepAction {
    /// Continue normal execution.
    Continue,
    /// Pause for human checkpoint review.
    PauseForHumanCheckpoint,
}

// ── AgentKillReason ─────────────────────────────────────────────────────────

/// Reason an agent was killed.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentKillReason {
    /// No heartbeat received within configured interval.
    HeartbeatTimeout { interval: Duration, elapsed: Duration },
    /// Resource budget exhausted.
    BudgetExhausted {
        resource: String,
        used: String,
        max: String,
    },
    /// Manually killed by user.
    ManualKill,
}

impl std::fmt::Display for AgentKillReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AgentKillReason::HeartbeatTimeout { interval, elapsed } => {
                write!(
                    f,
                    "agent killed: no heartbeat for {:.1}s (interval: {:.1}s)",
                    elapsed.as_secs_f64(),
                    interval.as_secs_f64()
                )
            }
            AgentKillReason::BudgetExhausted { resource, used, max } => {
                write!(f, "agent killed: {resource} budget exhausted ({used}/{max})")
            }
            AgentKillReason::ManualKill => write!(f, "agent killed: manual termination"),
        }
    }
}

// ── ResourceBudget ──────────────────────────────────────────────────────────

/// Tracks resource usage against configured limits.
#[derive(Debug, Clone)]
pub struct ResourceBudget {
    pub max_requests: Option<u32>,
    pub requests_used: u32,
    pub max_memory_bytes: Option<u64>,
    pub memory_used_bytes: u64,
    pub max_runtime: Option<Duration>,
    pub started_at: Instant,
}

impl ResourceBudget {
    pub fn new(
        max_requests: Option<u32>,
        max_memory_bytes: Option<u64>,
        max_runtime: Option<Duration>,
    ) -> Self {
        Self {
            max_requests,
            requests_used: 0,
            max_memory_bytes,
            memory_used_bytes: 0,
            max_runtime,
            started_at: Instant::now(),
        }
    }

    /// Check all budget limits. Returns Err with kill reason if any exceeded.
    pub fn check(&self) -> Result<(), AgentKillReason> {
        // Check request budget
        if let Some(max) = self.max_requests {
            if self.requests_used >= max {
                return Err(AgentKillReason::BudgetExhausted {
                    resource: "requests".to_string(),
                    used: self.requests_used.to_string(),
                    max: max.to_string(),
                });
            }
        }

        // Check memory budget
        if let Some(max) = self.max_memory_bytes {
            if self.memory_used_bytes >= max {
                return Err(AgentKillReason::BudgetExhausted {
                    resource: "memory".to_string(),
                    used: format!("{}MB", self.memory_used_bytes / (1024 * 1024)),
                    max: format!("{}MB", max / (1024 * 1024)),
                });
            }
        }

        // Check runtime budget
        if let Some(max) = self.max_runtime {
            let elapsed = self.started_at.elapsed();
            if elapsed >= max {
                return Err(AgentKillReason::BudgetExhausted {
                    resource: "runtime".to_string(),
                    used: format!("{:.1}s", elapsed.as_secs_f64()),
                    max: format!("{:.1}s", max.as_secs_f64()),
                });
            }
        }

        Ok(())
    }

    /// Record a network request.
    pub fn record_request(&mut self) {
        self.requests_used += 1;
    }

    /// Record memory usage.
    pub fn record_memory(&mut self, bytes: u64) {
        self.memory_used_bytes += bytes;
    }

    /// Elapsed time since budget started.
    pub fn elapsed(&self) -> Duration {
        self.started_at.elapsed()
    }

    /// Remaining requests before budget exhaustion.
    pub fn requests_remaining(&self) -> Option<u32> {
        self.max_requests
            .map(|max| max.saturating_sub(self.requests_used))
    }

    /// Remaining runtime before budget exhaustion.
    pub fn runtime_remaining(&self) -> Option<Duration> {
        self.max_runtime
            .map(|max| max.saturating_sub(self.started_at.elapsed()))
    }
}

// ── AgentRuntime ────────────────────────────────────────────────────────────

/// Runtime safety wrapper for agent execution.
///
/// Created when an @agent_task function is called. Provides:
/// - Dead man's switch via heartbeat monitoring
/// - Human checkpoint pausing at configured frequency
/// - Resource budget enforcement (requests, memory, runtime)
/// - Trust score tracking between agent pairs
#[derive(Debug)]
pub struct AgentRuntime {
    pub agent_id: String,
    pub heartbeat_interval: Option<Duration>,
    pub last_heartbeat: Instant,
    pub checkpoint_frequency: Option<u32>,
    pub steps_executed: u32,
    pub steps_since_checkpoint: u32,
    pub budget: ResourceBudget,
    pub killed: bool,
    pub kill_reason: Option<AgentKillReason>,
    pub trust_scores: TrustScoreRegistry,
}

impl AgentRuntime {
    pub fn new(
        agent_id: String,
        heartbeat_interval: Option<Duration>,
        checkpoint_frequency: Option<u32>,
        budget: ResourceBudget,
    ) -> Self {
        Self {
            agent_id,
            heartbeat_interval,
            last_heartbeat: Instant::now(),
            checkpoint_frequency,
            steps_executed: 0,
            steps_since_checkpoint: 0,
            budget,
            killed: false,
            kill_reason: None,
            trust_scores: TrustScoreRegistry::new(),
        }
    }

    /// Called before each agent step. Returns the action to take.
    ///
    /// Returns `Err` if the agent should be killed (heartbeat timeout, budget exhausted).
    /// Returns `Ok(PauseForHumanCheckpoint)` if a checkpoint is due.
    /// Returns `Ok(Continue)` for normal execution.
    pub fn pre_step(&mut self) -> Result<StepAction, AgentKillReason> {
        // Already killed?
        if self.killed {
            return Err(self
                .kill_reason
                .clone()
                .unwrap_or(AgentKillReason::ManualKill));
        }

        // Dead man's switch: check heartbeat timeout
        if let Some(interval) = self.heartbeat_interval {
            let elapsed = self.last_heartbeat.elapsed();
            if elapsed > interval {
                self.killed = true;
                let reason = AgentKillReason::HeartbeatTimeout { interval, elapsed };
                self.kill_reason = Some(reason.clone());
                return Err(reason);
            }
        }

        // Budget checks
        self.budget.check().map_err(|reason| {
            self.killed = true;
            self.kill_reason = Some(reason.clone());
            reason
        })?;

        // Increment step counters
        self.steps_executed += 1;
        self.steps_since_checkpoint += 1;

        // Human checkpoint
        if let Some(freq) = self.checkpoint_frequency {
            if self.steps_since_checkpoint >= freq {
                self.steps_since_checkpoint = 0;
                return Ok(StepAction::PauseForHumanCheckpoint);
            }
        }

        Ok(StepAction::Continue)
    }

    /// Reset the heartbeat timer.
    pub fn heartbeat(&mut self) {
        self.last_heartbeat = Instant::now();
    }

    /// Record a network request against the budget.
    pub fn record_request(&mut self) {
        self.budget.record_request();
    }

    /// Manually kill this agent.
    pub fn kill(&mut self) {
        self.killed = true;
        self.kill_reason = Some(AgentKillReason::ManualKill);
    }

    /// Check if the agent is still alive.
    pub fn is_alive(&self) -> bool {
        !self.killed
    }

    /// Produce a human-readable summary of runtime stats.
    pub fn summary(&self) -> String {
        let status = if self.killed { "KILLED" } else { "ALIVE" };
        let kill_info = self
            .kill_reason
            .as_ref()
            .map(|r| format!(" ({r})"))
            .unwrap_or_default();
        format!(
            "Agent '{}': {} steps, {}/{} requests, {:.1}s elapsed, status: {}{}",
            self.agent_id,
            self.steps_executed,
            self.budget.requests_used,
            self.budget
                .max_requests
                .map(|m| m.to_string())
                .unwrap_or("unlimited".to_string()),
            self.budget.elapsed().as_secs_f64(),
            status,
            kill_info,
        )
    }

    /// Record a successful inter-agent call: increase trust from this agent to callee.
    pub fn record_successful_call(&mut self, callee_id: &str) {
        self.trust_scores
            .update_score(&self.agent_id, callee_id, 0.05);
    }

    /// Record a failed inter-agent call: decrease trust from this agent to callee.
    pub fn record_failed_call(&mut self, callee_id: &str) {
        self.trust_scores
            .update_score(&self.agent_id, callee_id, -0.1);
    }

    /// Get trust score from this agent to another.
    pub fn trust_for(&self, callee_id: &str) -> f64 {
        self.trust_scores.get_score(&self.agent_id, callee_id)
    }
}

// ── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn make_runtime(
        heartbeat: Option<Duration>,
        checkpoint: Option<u32>,
        max_requests: Option<u32>,
        max_runtime: Option<Duration>,
    ) -> AgentRuntime {
        AgentRuntime::new(
            "test_agent".to_string(),
            heartbeat,
            checkpoint,
            ResourceBudget::new(max_requests, None, max_runtime),
        )
    }

    // ── pre_step basic ──────────────────────────────────────────────────

    #[test]
    fn pre_step_no_limits_returns_continue() {
        let mut rt = make_runtime(None, None, None, None);
        assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
    }

    #[test]
    fn pre_step_heartbeat_within_interval_returns_continue() {
        let mut rt = make_runtime(Some(Duration::from_secs(60)), None, None, None);
        assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
    }

    #[test]
    fn pre_step_heartbeat_expired_returns_timeout() {
        let mut rt = make_runtime(Some(Duration::from_millis(1)), None, None, None);
        // Wait for heartbeat to expire
        std::thread::sleep(Duration::from_millis(5));
        let err = rt.pre_step().unwrap_err();
        assert!(matches!(err, AgentKillReason::HeartbeatTimeout { .. }));
        assert!(rt.killed);
    }

    #[test]
    fn heartbeat_resets_timer() {
        let mut rt = make_runtime(Some(Duration::from_millis(50)), None, None, None);
        std::thread::sleep(Duration::from_millis(30));
        rt.heartbeat(); // reset
        std::thread::sleep(Duration::from_millis(30));
        // Total 60ms elapsed but only 30ms since last heartbeat (interval is 50ms)
        assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
    }

    // ── Budget: requests ────────────────────────────────────────────────

    #[test]
    fn pre_step_under_request_limit_returns_continue() {
        let mut rt = make_runtime(None, None, Some(10), None);
        rt.record_request(); // 1/10
        assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
    }

    #[test]
    fn pre_step_exceeding_requests_returns_budget_exhausted() {
        let mut rt = make_runtime(None, None, Some(2), None);
        rt.record_request();
        rt.record_request();
        let err = rt.pre_step().unwrap_err();
        match &err {
            AgentKillReason::BudgetExhausted { resource, .. } => {
                assert_eq!(resource, "requests");
            }
            other => panic!("expected BudgetExhausted, got {other:?}"),
        }
        assert!(rt.killed);
    }

    #[test]
    fn record_request_increments_counter() {
        let mut rt = make_runtime(None, None, Some(100), None);
        assert_eq!(rt.budget.requests_used, 0);
        rt.record_request();
        assert_eq!(rt.budget.requests_used, 1);
        rt.record_request();
        assert_eq!(rt.budget.requests_used, 2);
    }

    // ── Budget: runtime ─────────────────────────────────────────────────

    #[test]
    fn pre_step_within_runtime_limit_returns_continue() {
        let mut rt = make_runtime(None, None, None, Some(Duration::from_secs(60)));
        assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
    }

    #[test]
    fn pre_step_runtime_exceeded_returns_budget_exhausted() {
        let mut rt = make_runtime(None, None, None, Some(Duration::from_millis(1)));
        std::thread::sleep(Duration::from_millis(5));
        let err = rt.pre_step().unwrap_err();
        match &err {
            AgentKillReason::BudgetExhausted { resource, .. } => {
                assert_eq!(resource, "runtime");
            }
            other => panic!("expected BudgetExhausted, got {other:?}"),
        }
    }

    // ── Checkpoints ─────────────────────────────────────────────────────

    #[test]
    fn checkpoint_frequency_pauses_at_correct_step() {
        let mut rt = make_runtime(None, Some(5), None, None);
        for _ in 0..4 {
            assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
        }
        assert_eq!(
            rt.pre_step().unwrap(),
            StepAction::PauseForHumanCheckpoint
        );
    }

    #[test]
    fn checkpoint_counter_resets_after_checkpoint() {
        let mut rt = make_runtime(None, Some(3), None, None);
        // First 3 steps
        assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
        assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
        assert_eq!(
            rt.pre_step().unwrap(),
            StepAction::PauseForHumanCheckpoint
        );
        // Next 3 steps (counter reset)
        assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
        assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
        assert_eq!(
            rt.pre_step().unwrap(),
            StepAction::PauseForHumanCheckpoint
        );
    }

    // ── Kill ────────────────────────────────────────────────────────────

    #[test]
    fn kill_sets_killed_and_pre_step_returns_manual_kill() {
        let mut rt = make_runtime(None, None, None, None);
        rt.kill();
        assert!(rt.killed);
        assert!(!rt.is_alive());
        let err = rt.pre_step().unwrap_err();
        assert_eq!(err, AgentKillReason::ManualKill);
    }

    // ── Summary ─────────────────────────────────────────────────────────

    #[test]
    fn summary_produces_readable_output() {
        let mut rt = make_runtime(None, None, Some(100), None);
        rt.record_request();
        rt.record_request();
        let _ = rt.pre_step();
        let s = rt.summary();
        assert!(s.contains("test_agent"));
        assert!(s.contains("1 steps")); // 1 step executed
        assert!(s.contains("2/100 requests"));
        assert!(s.contains("ALIVE"));
    }

    // ── Display ─────────────────────────────────────────────────────────

    #[test]
    fn kill_reason_display_formats_correctly() {
        let hb = AgentKillReason::HeartbeatTimeout {
            interval: Duration::from_secs(30),
            elapsed: Duration::from_secs(45),
        };
        assert!(hb.to_string().contains("no heartbeat"));
        assert!(hb.to_string().contains("45.0s"));
        assert!(hb.to_string().contains("30.0s"));

        let budget = AgentKillReason::BudgetExhausted {
            resource: "requests".to_string(),
            used: "100".to_string(),
            max: "50".to_string(),
        };
        assert!(budget.to_string().contains("requests budget exhausted"));
        assert!(budget.to_string().contains("100/50"));

        let manual = AgentKillReason::ManualKill;
        assert!(manual.to_string().contains("manual termination"));
    }

    // ── Combined ────────────────────────────────────────────────────────

    #[test]
    fn combined_heartbeat_budget_checkpoint() {
        let mut rt = AgentRuntime::new(
            "combined_agent".to_string(),
            Some(Duration::from_secs(60)),
            Some(5),
            ResourceBudget::new(Some(100), Some(1024 * 1024 * 512), Some(Duration::from_secs(300))),
        );
        // Normal steps
        for _ in 0..4 {
            assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
        }
        // Step 5 triggers checkpoint
        assert_eq!(
            rt.pre_step().unwrap(),
            StepAction::PauseForHumanCheckpoint
        );
        // Continue after checkpoint
        assert_eq!(rt.pre_step().unwrap(), StepAction::Continue);
        assert!(rt.is_alive());
    }

    // ── Trust Scores ────────────────────────────────────────────────────

    #[test]
    fn trust_scores_default_is_0_5() {
        let rt = make_runtime(None, None, None, None);
        assert!((rt.trust_for("other_agent") - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn record_successful_call_increases_trust() {
        let mut rt = make_runtime(None, None, None, None);
        let before = rt.trust_for("callee");
        rt.record_successful_call("callee");
        let after = rt.trust_for("callee");
        assert!((after - before - 0.05).abs() < f64::EPSILON);
        assert!((after - 0.55).abs() < f64::EPSILON);
    }

    #[test]
    fn record_failed_call_decreases_trust() {
        let mut rt = make_runtime(None, None, None, None);
        let before = rt.trust_for("callee");
        rt.record_failed_call("callee");
        let after = rt.trust_for("callee");
        assert!((before - after - 0.1).abs() < f64::EPSILON);
        assert!((after - 0.4).abs() < f64::EPSILON);
    }

    #[test]
    fn trust_score_clamped_at_zero() {
        let mut rt = make_runtime(None, None, None, None);
        // Reduce trust 6 times (-0.1 each) from 0.5 -> should clamp at 0.0
        for _ in 0..6 {
            rt.record_failed_call("bad_agent");
        }
        assert!((rt.trust_for("bad_agent")).abs() < f64::EPSILON);
    }

    #[test]
    fn trust_score_clamped_at_one() {
        let mut rt = make_runtime(None, None, None, None);
        // Increase trust 20 times (+0.05 each) from 0.5 -> should clamp at 1.0
        for _ in 0..20 {
            rt.record_successful_call("great_agent");
        }
        assert!((rt.trust_for("great_agent") - 1.0).abs() < f64::EPSILON);
    }

    // ── ResourceBudget helpers ──────────────────────────────────────────

    #[test]
    fn requests_remaining_tracks_correctly() {
        let mut budget = ResourceBudget::new(Some(10), None, None);
        assert_eq!(budget.requests_remaining(), Some(10));
        budget.record_request();
        budget.record_request();
        assert_eq!(budget.requests_remaining(), Some(8));
    }

    #[test]
    fn runtime_remaining_decreases() {
        let budget = ResourceBudget::new(None, None, Some(Duration::from_secs(60)));
        let remaining = budget.runtime_remaining().unwrap();
        assert!(remaining <= Duration::from_secs(60));
        assert!(remaining >= Duration::from_secs(59)); // should be very close to 60
    }

    #[test]
    fn memory_budget_check() {
        let mut budget = ResourceBudget::new(None, Some(1024), None);
        budget.record_memory(512);
        assert!(budget.check().is_ok());
        budget.record_memory(600); // total: 1112 > 1024
        let err = budget.check().unwrap_err();
        match err {
            AgentKillReason::BudgetExhausted { resource, .. } => {
                assert_eq!(resource, "memory");
            }
            _ => panic!("expected memory budget exhausted"),
        }
    }
}

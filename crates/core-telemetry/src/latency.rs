use std::collections::HashMap;
use std::time::Instant;
use tracing::warn;

/// Budget in microseconds per stage
#[derive(Debug, Clone)]
pub struct LatencyBudget {
    pub stages: HashMap<&'static str, u64>,
}

impl LatencyBudget {
    /// Default per-stage budgets for the hot buy path
    pub fn default_buy() -> Self {
        let mut stages = HashMap::new();
        stages.insert("event_arrival_to_parse", 5_000);    // 5ms
        stages.insert("safety_checks", 30_000);             // 30ms
        stages.insert("sizing", 5_000);                     // 5ms
        stages.insert("tx_build", 10_000);                  // 10ms
        stages.insert("tx_sign", 2_000);                    // 2ms
        stages.insert("tx_submit", 10_000);                 // 10ms
        stages.insert("first_confirm", 100_000);            // 100ms
        stages.insert("total", 150_000);                    // 150ms end-to-end
        Self { stages }
    }
}

/// Tracks timing per stage and logs budget violations
pub struct LatencyTracker {
    pub trade_id: Option<i64>,
    pub position_id: Option<String>,
    timings: Vec<(String, u64)>, // (stage, micros)
    budget: LatencyBudget,
}

impl LatencyTracker {
    pub fn new(budget: LatencyBudget) -> Self {
        Self { trade_id: None, position_id: None, timings: Vec::new(), budget }
    }

    pub fn record_stage(&mut self, stage: &str, duration_us: u64) {
        if let Some(&budget_us) = self.budget.stages.get(stage) {
            if duration_us > budget_us {
                warn!(
                    stage = stage,
                    duration_us = duration_us,
                    budget_us = budget_us,
                    over_by_us = duration_us.saturating_sub(budget_us),
                    "Latency budget exceeded"
                );
            }
        }
        self.timings.push((stage.to_string(), duration_us));
    }

    pub fn summary(&self) -> serde_json::Value {
        let map: serde_json::Map<_, _> = self.timings.iter()
            .map(|(k, v)| (k.clone(), serde_json::json!(v)))
            .collect();
        serde_json::Value::Object(map)
    }
}

/// RAII timer that records on drop
pub struct StageTimer<'a> {
    tracker: &'a mut LatencyTracker,
    stage: &'static str,
    start: Instant,
}

impl<'a> StageTimer<'a> {
    pub fn new(tracker: &'a mut LatencyTracker, stage: &'static str) -> Self {
        Self { tracker, stage, start: Instant::now() }
    }
}

impl<'a> Drop for StageTimer<'a> {
    fn drop(&mut self) {
        let elapsed_us = self.start.elapsed().as_micros() as u64;
        self.tracker.record_stage(self.stage, elapsed_us);
    }
}

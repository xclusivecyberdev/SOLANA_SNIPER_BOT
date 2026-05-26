use core_types::{ThreatEvent, ThreatAction, ExitReason};

/// Determine exit action from a ThreatEvent.
/// Returns (fraction_to_sell, exit_reason, is_emergency) or None if hold.
pub fn evaluate_threat_exit(event: &ThreatEvent) -> Option<(f64, ExitReason, bool)> {
    // Check for immediate-exit signals regardless of score
    let desc = &event.triggering_signal.description.to_lowercase();
    let is_dev_sell = desc.contains("dev wallet") && desc.contains("sold");
    let is_lp_removal = desc.contains("lp removal");
    let is_coordinated = desc.contains("coordinated dump") || desc.contains("coordinated");
    let is_owner_change = desc.contains("pool account owner changed");
    let is_mint_change = desc.contains("mint authority became");

    if is_dev_sell || is_lp_removal || is_coordinated || is_owner_change || is_mint_change {
        return Some((1.0, ExitReason::ThreatEngine, true));
    }

    match &event.score.recommended_action {
        ThreatAction::ImmediateExit => Some((1.0, ExitReason::ThreatEngine, true)),
        ThreatAction::ReducePosition(fraction) => Some((*fraction, ExitReason::ThreatEngine, false)),
        ThreatAction::Hold => None,
    }
}

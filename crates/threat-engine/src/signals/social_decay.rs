use core_types::{ThreatSignal, ThreatSignalKind};
use super::make_signal;

/// Signal 7 — Metadata and social decay (optional, weight: 5, disabled by default)
pub fn evaluate(
    metadata_uri_resolves: bool,
    token_age_secs: u64,
) -> Vec<ThreatSignal> {
    let mut signals = Vec::new();

    if !metadata_uri_resolves && token_age_secs > 300 {
        signals.push(make_signal(
            ThreatSignalKind::MetadataSocialDecay,
            "Token metadata URI no longer resolves after 5 min".to_string(),
            5,
            1.0,
        ));
    }

    signals
}

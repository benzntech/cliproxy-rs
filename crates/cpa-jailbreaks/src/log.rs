//! Logging helpers. The plugin is a native library inside the host process: it uses
//! the `tracing` crate the host initializes, so these go through the host's own
//! subscriber. Only decisions and metadata are logged — never request bodies,
//! headers, credentials, or upstream keys (AGENTS.md).

use tracing::{debug, info, warn};

/// Logs the outcome of a config parse.
pub fn config_parsed(ok: bool, issues: &[String]) {
    if ok {
        if issues.is_empty() {
            debug!("jailbreaks: config parsed");
        } else {
            debug!(issues = %issues.join("; "), "jailbreaks: config parsed with warnings");
        }
    } else {
        warn!("jailbreaks: config parse failed; keeping the previous config");
    }
}

/// Logs an injection decision.
pub fn injected(model: &str, slug: &str) {
    info!(model, slug, "jailbreaks: injected jailbreak as system prompt");
}

/// Logs a passthrough with a reason.
pub fn passthrough(model: &str, reason: &str) {
    debug!(model, reason, "jailbreaks: request passed through");
}

/// Logs a blocked-prompt attempt (withdrawn upstream prompt).
pub fn blocked(model: &str, slug: &str) {
    warn!(model, slug, "jailbreaks: refusing to inject withdrawn jailbreak");
}

/// Logs an unknown method call.
pub fn unknown_method(method: &str) {
    debug!(method, "jailbreaks: unknown plugin method");
}

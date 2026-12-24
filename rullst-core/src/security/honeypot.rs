//! Whether this process built a `HoneypotLayer` (`rullst-security`), so that
//! `Server` can say at start-up when unmatched paths do not reach it.

use std::sync::atomic::{AtomicBool, Ordering};

static MOUNTED: AtomicBool = AtomicBool::new(false);

/// Called by `rullst_security::HoneypotLayer` when it wraps a service. Not
/// part of the public API.
#[doc(hidden)]
pub fn note_honeypot_layer() {
    MOUNTED.store(true, Ordering::Relaxed);
}

/// Whether [`note_honeypot_layer`] was called in this process, whatever
/// router the layer wrapped.
pub(crate) fn honeypot_layer_noted() -> bool {
    MOUNTED.load(Ordering::Relaxed)
}

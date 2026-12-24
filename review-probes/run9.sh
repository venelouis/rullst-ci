set -u
echo "## author tests"
cargo test -q -p rullst-core --all-features --lib -- unmatched honeypot unknown 2>&1 | grep -E "test result|FAILED|panicked|error"
cargo test -q -p rullst-core --all-features --test unknown_configuration_keys 2>&1 | grep -E "test result|FAILED|panicked|error"
cargo test -q -p rullst-security --all-features --test honeypot_unmatched_paths 2>&1 | grep -E "test result|FAILED|panicked|error"
cargo test -q -p rullst-security --all-features --lib honey 2>&1 | grep -E "test result|FAILED|panicked|error"
cargo test -q -p cargo-rullst --bins --lib rullst_toml 2>&1 | grep -E "test result|FAILED|panicked|error"
echo "## probes"
cp review-probes/review_traps.rs rullst-security/tests/
cat >> rullst-core/src/security/honeypot.rs <<'X'
/// Review probe.
#[doc(hidden)]
pub fn review_len() -> usize {
    TRAPS.lock().unwrap_or_else(PoisonError::into_inner).len()
}
X
sed -i 's/^pub use honeypot::note_honeypot_layer;/pub use honeypot::{note_honeypot_layer, review_len};/' rullst-core/src/security/mod.rs
cargo test -q -p rullst-security --all-features --test review_traps -- --nocapture --test-threads 1 2>&1 | grep -vE "^running|^$|Compiling"
cargo test -q --release -p rullst-security --all-features --test review_traps -- --nocapture --test-threads 1 2>&1 | grep -E "OBS up|OBS [0-9]|== (size|routes|counting)|live|threads|bytes. .OBS up"
git checkout -q rullst-core/src/security; rm rullst-security/tests/review_traps.rs
echo "## tests without the fix"
mutate() { echo "-- $1"; sed -i "$3" "$2"; git diff --stat -- "$2" | tail -1; shift 3; "$@" 2>&1 | grep -E "test result|panicked at|^error" | head -4; git checkout -q rullst-core rullst-security; }
mutate "no report of unknown keys" rullst-core/src/server/builder/startup.rs 's/^        report_unknown_keys(&unknown_keys);/        let _ = (\&unknown_keys, report_unknown_keys as fn(_));/' cargo test -q -p rullst-core --all-features --test unknown_configuration_keys
mutate "handlers not wrapped first" rullst-core/src/server/unmatched.rs 's/app.clone().with_state::<()>(())/app.clone()/' cargo test -q -p rullst-security --all-features --test honeypot_unmatched_paths
mutate "static traps asked as others" rullst-core/src/server/unmatched.rs 's/if is_static_path(path) {$/if path.is_empty() {/' cargo test -q -p rullst-core --all-features --lib unmatched
mutate "dead lists kept" rullst-core/src/security/honeypot.rs 's/^    noted.retain.*$//' cargo test -q -p rullst-core --all-features --lib honeypot
mutate "layer notes nothing" rullst-security/src/honey/middleware.rs 's/^        rullst_core::security::note_honeypot_layer.*$//' cargo test -q -p rullst-security --all-features --test honeypot_unmatched_paths
echo "## clippy"
cargo clippy -q -p rullst-core -p rullst-security -p cargo-rullst --all-features --all-targets -- -D warnings 2>&1 | tail -n 5
echo "## end"

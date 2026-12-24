# The author's tests, first as they are, then with each fix taken out.
set -u
export CARGO_TARGET_DIR=$HOME/target
core() { cargo test -q -p rullst-core --lib -- "$@" 2>&1 | grep -aE "^test result|FAILED|failed$|^    [a-z_:]+$|^error" | sort -u | head -30; }
hon() { cargo test -q -p rullst-security --test honeypot_unmatched_paths 2>&1 | grep -aE "^test result|FAILED|^    [a-z_]+$|^error" | sort -u; }
sec() { cargo test -q -p rullst-security --lib rate_limit 2>&1 | grep -aE "^test result|FAILED|^    [a-z_:]+$|^error" | sort -u; }
echo "== as is"; core stream_end known_keys unmatched rate_limit limits warning_tests static_cache honeypot; hon; sec
undo() { git checkout -q -- rullst-core rullst-security; }
echo "== core: no Retry-After"; sed -i 's/if let Some(seconds) = retry_after {/if let Some(seconds) = retry_after.filter(|_| false) {/' rullst-core/src/resilience_rate_limit.rs; git diff --stat | tail -1; core rate_limit; undo
echo "== security: no Retry-After"; sed -i 's/if let Some(left) = refused.retry_after {/if let Some(left) = refused.retry_after.filter(|_| false) {/' rullst-security/src/rate_limit/peer.rs; git diff --stat | tail -1; sec; undo
echo "== security: own window ignored at the /48"; sed -i 's/\.map(|left| left.max(self.per_peer.exhausted_for(&peer_key)))/.map(|left| left)/' rullst-security/src/rate_limit/peer.rs; git diff --stat | tail -1; sec; undo
echo "== no access-log line on the mount"; sed -i 's/mount_static_assets(app, access_log)/mount_static_assets(app, None)/' rullst-core/src/server/stack.rs; git diff --stat | tail -1; hon; undo
echo "== no honeypot warning"; sed -i 's/(honeypot \&\& !answers_unmatched_paths(app))/(false \&\& honeypot \&\& !answers_unmatched_paths(app))/' rullst-core/src/server/unmatched.rs; git diff --stat | tail -1; core unmatched; hon; undo
echo "== layer not noted"; sed -i '/note_honeypot_layer();/d' rullst-security/src/honey/middleware.rs; git diff --stat | tail -1; hon; undo
echo "== only [server] keys"; sed -i '/("database", DatabaseConfig::unknown_keys(content)),/d;/("security", SecurityConfig::unknown_keys(content)),/d' rullst-core/src/config/known_keys.rs; git diff --stat | tail -1; core known_keys limits; undo
echo "== start-up does not report"; sed -i 's/^        report_unknown_keys(&unknown_keys);/        let _ = \&unknown_keys;/' rullst-core/src/server/builder/startup.rs; git diff --stat | tail -1; cargo test -q -p rullst-core --lib 2>&1 | grep -aE "^test result|FAILED|^error" | sort -u; undo
echo "== a key missing from the list"; sed -i '/"hsts_preload",/d' rullst-core/src/config/known_keys.rs; git diff --stat | tail -1; core known_keys; undo
echo "== stream end not marked"; python3 - <<'P'
import re
p='rullst-core/src/realtime/sse.rs';s=open(p).read()
s=s.replace("            .insert(crate::server::StreamEnd(deadline));","            .insert(deadline);");open(p,'w').write(s)
P
git diff --stat | tail -1; core stream_end; undo
echo "== end never cleared"; sed -i 's/end.set(response.extensions().get::<StreamEnd>().copied());/if let Some(e) = response.extensions().get::<StreamEnd>().copied() { end.set(Some(e)); }/' rullst-core/src/server/limits/stream_end.rs; git diff --stat | tail -1; core stream_end; undo

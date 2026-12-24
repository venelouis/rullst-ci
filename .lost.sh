set -e
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 RULLST_REQUIRE_TESTCONTAINERS=true
[ "$1" = old ] && { git worktree add -q --detach /tmp/old 3ac7363f6; cp .lost.py /tmp/; cd /tmp/old; python3 /tmp/.lost.py /tmp/old; } || python3 .lost.py $PWD
set +e
T="cargo test -q -p rullst-capital --features quota-sql,webhook-sql,axum --test quota_sql_mariadb calls_at_once -- --nocapture"
cargo test -q -p rullst-capital --features quota-sql,webhook-sql,axum --test quota_sql_mariadb --no-run 2>&1 | grep -E "^error" -A9
f=0; for i in $(seq 14); do for k in 1 2; do ( $T > /tmp/o$i-$k 2>&1; echo "exit $?" >> /tmp/o$i-$k ) & done; wait; done
grep -h "^exit" /tmp/o*-* | sort | uniq -c
grep -hE "RELEASE|RETRY|ATTEMPT|lost" /tmp/o*-* | sed -E 's/sub_[0-9_]+/sub/; s/[0-9.]+m?s$/T/' | sort | uniq -c | sort -rn | head -30
grep -E "RELEASE|RETRY|lost|panicked" /tmp/o*-* | head -40

set -e
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 RULLST_REQUIRE_TESTCONTAINERS=true
git worktree add -q --detach /tmp/old 3ac7363f6; python3 .lost.py /tmp/old; python3 .lost.py $PWD
B="cargo test -q -p rullst-capital --features quota-sql,webhook-sql,axum --test quota_sql_mariadb"
CARGO_TARGET_DIR=/tmp/tn $B --no-run 2>&1 | grep -E "^error" -A9 || true
(cd /tmp/old; CARGO_TARGET_DIR=/tmp/to $B --no-run 2>&1 | grep -E "^error" -A9 || true)
docker pull -q mariadb:11.8; docker pull -q mariadb:11.4
set +e
for i in 1 2 3 4; do (while :; do dd if=/dev/zero of=/tmp/burn$i bs=64k count=3000 oflag=dsync status=none; sync; done) & done
for i in 1 2; do (while :; do :; done) & done
for i in $(seq 10); do for v in n o; do for k in 1 2; do ( [ $v = o ] && cd /tmp/old; CARGO_TARGET_DIR=/tmp/t$v timeout 600 $B calls_at_once -- --nocapture > /tmp/o$v$i-$k 2>&1; echo "exit $?" >> /tmp/o$v$i-$k ) & p="$p $!"; done; wait $p; p=; done; done
for v in n o; do echo "== $v"; grep -h "^exit" /tmp/o$v*-* | sort | uniq -c
grep -hE "^(SLOW|RELEASE|RETRY|ATTEMPT|ERROR)|panicked" /tmp/o$v*-* | sed -E 's/sub_[0-9]+_[0-9]+/sub/; s/[0-9.]+m?s$/T/; s/\([0-9]+\) //' | cut -c1-140 | sort | uniq -c | sort -rn | head -20
grep -hE "^(RELEASE|RETRY)" /tmp/o$v*-* | sort -t' ' -k6 | tail -12; done
kill $(jobs -p) 2>/dev/null; exit 0

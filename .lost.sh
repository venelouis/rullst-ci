set -e
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 RULLST_REQUIRE_TESTCONTAINERS=true
R=$PWD; [ "$1" = old ] && { git worktree add -q --detach /tmp/old 3ac7363f6; R=/tmp/old; }
sed -i 's/{claim:?}/claim/' .lost.py
python3 .lost.py $R; cd $R
B="cargo test -q -p rullst-capital --features quota-sql,webhook-sql,axum --test quota_sql_mariadb"
$B --no-run 2>&1 | grep -E "^error" -A9 || true
set +e
end=$((SECONDS+1800)); i=0
while [ $SECONDS -lt $end ]; do i=$((i+1)); for k in 1 2; do ( timeout 600 $B -- --nocapture > /tmp/o$i-$k 2>&1; echo "exit $?" >> /tmp/o$i-$k ) & done; wait; docker ps -aq | xargs -r docker rm -f >/dev/null 2>&1; done
grep -h "^exit" /tmp/o*-* | sort | uniq -c
grep -lE "^LOST" /tmp/o*-*
grep -hE "^(SLOW|RELEASE|LOST|LATER|ATTEMPT|ERROR|END|BEGIN|STATE)|panicked" /tmp/o*-* | cut -c1-230 | head -100
